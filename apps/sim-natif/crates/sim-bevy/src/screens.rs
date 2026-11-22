//! Pages du jeu sur le modèle du site Alpha Academy (alphalab-portal), avec le
//! contenu de l'Académie de Pilotage Virtuelle :
//!
//! | Page du jeu        | Modèle Alpha    |
//! |--------------------|-----------------|
//! | Cours théoriques   | Curriculum      |
//! | Leçon              | Module          |
//! | Quiz               | Quiz            |
//! | Vols encadrés      | Évaluations     |
//! | Débriefing         | Résultat        |
//! | Planifier un vol   | Calendrier      |
//! | Carnet de vol      | Profil          |
//! | Paramètres         | Paramètres      |
//! | Vol libre          | (choix avion)   |
//!
//! Toutes utilisent la coque du tableau de bord (`dashboard::spawn_shell` :
//! barre d'icônes, barre du haut, colonne défilante) et se pilotent à la
//! souris ; Échap revient en arrière. Le contenu de la page est reconstruit à
//! chaque action (`Act`), ce qui garde le code simple.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::career::{
    format_day, missions, relative_day, today_epoch_day, verrou_mission, ActiveMission, Career, FlightKind, LaunchRequest, ObjKind,
    PlannedFlight,
};
use crate::dashboard::{
    self, card, fonts, image, lesson_badge, pill_dot, section_header, spawn_shell, text, DashAction, DashArt, Fonts,
    Hover, SearchState, UpcomingList, ACTIVE_BG, AMBER, AMBER_BG, FAINT, GOLD, GOLD_HOVER, GREEN, GREEN_BG, HOVER_BG,
    INK, INPUT, LINE, MUTED, PANEL, PILL, RED, RED_BG, SOFT, TRACK, WHITE,
};
use crate::net;
use crate::pages::{self, AppState, CoursOuvert, GameOptions, OpenLesson, Selection, UiFonts};
use crate::render::Graphics;

// ---------------------------------------------------------------------------
// Actions des pages.
// ---------------------------------------------------------------------------
/// Action propre à une page, envoyée par un clic (`DashAction::Screen`).
#[derive(Event, Clone, Copy, Debug, PartialEq)]
pub(crate) enum Act {
    OuvrirLecon(usize),
    /// Graphe des modules : afficher les leçons du module `k`.
    ChoisirModule(usize),
    /// Clic sur une leçon encore verrouillée par le parcours guidé.
    LeconVerrouillee(usize),
    RetourCours,
    /// Entrer dans la salle de classe 3D pour assister à la leçon `i`.
    AssisterCours(usize),
    OuvrirQuiz(usize),
    Repondre(usize, usize),
    ValiderQuiz,
    RecommencerQuiz,
    OuvrirMission(usize),
    RetourMissions,
    DemarrerMission(usize),
    PlanifierMission(usize),
    PlanActivite(i8),
    PlanAvion(i8),
    PlanJour(i8),
    PlanHeure(i8),
    PlanItineraire(i8),
    PlanAltitude(i8),
    PlanCarburant(i8),
    PlanPassagers(i8),
    /// Carte du plan de vol : retirer le dernier point, effacer la route,
    /// basculer carte de navigation / carte VAC.
    RetirerPoint,
    EffacerRoute,
    /// 0 : carte de navigation, 1 : VAC de Maya-Maya, 2 : atlas de l'Afrique centrale.
    OngletCarte(u8),
    /// Atlas : pays précédent / suivant, aérodrome choisi (index dans les données).
    AtlasPays(i8),
    AtlasAerodrome(usize),
    Planifier,
    ChoisirAvion(usize),
    ChoisirScenario(usize),
    Decoller,
    BasculerSon,
    /// Espace instructeur : voler dans la situation n, modifier la mission n,
    /// nouvelle mission, recharger les missions, ouvrir un dossier (0 situations, 1 missions).
    VolerSituation(usize),
    ModifierMission(usize),
    NouvelleMission,
    RechargerMissions,
    OuvrirDossier(u8),
    BasculerMeteoReelle,
    /// Paramètres : région de départ suivante (prise en compte au prochain lancement).
    ChangerRegionDepart,
    BasculerPilote,
    ChangerGraphismes,
    /// Paramètres : changer la touche (false) ou le bouton de manette (true) de la commande `i`.
    Remapper(usize, bool),
    /// Paramètres : toutes les commandes par défaut.
    CommandesParDefaut,
    Compte,
    ActualiserCarnet,
}

fn act(a: Act) -> DashAction {
    DashAction::Screen(a)
}

// ---------------------------------------------------------------------------
// État des pages.
// ---------------------------------------------------------------------------
#[derive(Default, Clone, Copy, PartialEq)]
enum VueCours {
    #[default]
    Liste,
    Lecon(usize),
    Quiz(usize),
}

#[derive(Default, Clone, Copy, PartialEq)]
enum VueMissions {
    #[default]
    Liste,
    Briefing(usize),
}

struct QuizEnCours {
    reponses: Vec<Option<usize>>,
    score: Option<u32>,
}

/// Formulaire « Nouveau vol » de la page Planifier.
#[derive(Clone)]
struct Plan {
    activite: usize,
    avion: usize,
    /// Décalage en jours à partir d'aujourd'hui (0..=13).
    jour: i64,
    heure: u32,
    /// Plan de vol : itinéraire, altitude, carburant, passagers.
    vol: crate::plan_vol::PlanVol,
}

impl Default for Plan {
    fn default() -> Self {
        Self { activite: 0, avion: 0, jour: 1, heure: 9, vol: crate::plan_vol::PlanVol::default() }
    }
}

/// Avion du formulaire (imposé par la mission, sinon choisi) et vrai si c'est une mission.
fn avion_du_plan(backend: &net::Backend, plan: &Plan) -> (String, bool) {
    let acts = activites(backend);
    let id = acts.get(plan.activite.min(acts.len().saturating_sub(1))).and_then(|(_, id)| id.clone());
    match id.and_then(|id| missions().into_iter().find(|m| m.id == id)) {
        Some(m) => (m.aircraft_code, true),
        None => (pages::catalog_lists(backend).0.get(plan.avion).map(|(_, c)| c.clone()).unwrap_or_else(|| "C172".into()), false),
    }
}

/// Vérifications du plan de vol en cours de saisie.
fn verifier_plan(backend: &net::Backend, plan: &Plan) -> (crate::plan_vol::Calcul, Vec<crate::plan_vol::Verification>) {
    let (code, mission) = avion_du_plan(backend, plan);
    let a = crate::plan_vol::AvionPlan::depuis(&crate::fleet::aircraft(&code));
    let vol = vol_du_plan(plan, mission);
    (crate::plan_vol::calculer(&vol, &a, plan.heure, mission), crate::plan_vol::verifier(&vol, &a, plan.heure, mission))
}

/// Plan de vol effectif : une mission impose le tour de piste à Maya-Maya.
fn vol_du_plan(plan: &Plan, mission: bool) -> crate::plan_vol::PlanVol {
    let mut v = plan.vol.clone();
    if mission {
        v.choisir_itineraire(0);
    }
    v
}

#[derive(Resource, Default)]
struct Ecrans {
    cours: VueCours,
    missions: VueMissions,
    quiz: Option<QuizEnCours>,
    plan: Plan,
    /// Carte affichée dans le plan de vol : VAC de Maya-Maya (sinon navigation).
    onglet: u8,
    /// Atlas : 0 = toute la région, 1.. = pays de la CEEAC ; aérodrome choisi.
    atlas_pays: usize,
    atlas_ad: Option<String>,
    /// Module choisi dans le graphe des cours (sinon : le module en cours).
    module: Option<usize>,
    /// Message du parcours guidé (leçon verrouillée…).
    message: Option<String>,
    /// Incrémenté à chaque changement : déclenche la reconstruction de la page.
    rev: u32,
    /// Remappage en attente : (indice de la commande, manette ?).
    remap: Option<(usize, bool)>,
}

/// Image de la carte de navigation cliquable (ajout de points tournants).
#[derive(Component)]
struct CarteClic;

/// Carte des aérodromes de l'atlas, cliquable (choix d'un aérodrome).
#[derive(Component)]
struct CarteAtlasClic;

/// Pays affiché par l'atlas (`None` : toute la région).
fn pays_atlas(i: usize) -> Option<&'static str> {
    i.checked_sub(1).and_then(|k| crate::atlas::PAYS.get(k)).map(|p| p.0)
}

/// Conteneur du contenu de la page (reconstruit).
#[derive(Component)]
struct Contenu;

/// Données lues par les pages.
#[derive(SystemParam)]
struct Donnees<'w> {
    career: Res<'w, Career>,
    backend: Res<'w, net::Backend>,
    session: Res<'w, net::Session>,
    gfx: Res<'w, Graphics>,
    opts: Res<'w, GameOptions>,
    sel: Res<'w, Selection>,
    am: Res<'w, ActiveMission>,
    cartes: Res<'w, crate::carte_nav::Cartes>,
    ecrans_etat: Res<'w, Ecrans>,
    graphe: Res<'w, crate::graphe_modules::GrapheModules>,
}

const ETATS: [AppState; 8] = [
    AppState::Formation,
    AppState::Mission,
    AppState::Debrief,
    AppState::Planner,
    AppState::Carnet,
    AppState::Options,
    AppState::Selection,
    AppState::Instructeur,
];

pub(crate) struct ScreensPlugin;

/// Reconstruction du contenu des pages (le tableau de bord remplit ses listes après).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ReconstructionPages;

impl Plugin for ScreensPlugin {
    fn build(&self, app: &mut App) {
        let graphe = app.world_mut().resource_mut::<Assets<Image>>().add(Image::default());
        app.init_resource::<Ecrans>()
            .init_resource::<crate::carte_nav::Cartes>()
            .insert_resource(crate::graphe_modules::GrapheModules { image: graphe, n: 0, fait: usize::MAX })
            .add_event::<Act>();
        for s in ETATS {
            app.add_systems(OnEnter(s), entrer);
        }
        app.add_systems(
            Update,
            (dev_actes, echap, capturer_remap, traiter_actes, clic_carte, clic_atlas, preparer_cartes, preparer_graphe, reconstruire.in_set(ReconstructionPages), survol_modules).chain().run_if(|s: Res<State<AppState>>| ETATS.contains(s.get())),
        );
    }
}

/// Remappage en attente : la prochaine touche (ou le prochain bouton de
/// manette) devient la commande choisie, enregistrée dans `controls.toml`, et
/// les affectations du jeu sont rechargées aussitôt.
fn capturer_remap(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    mut ecrans: ResMut<Ecrans>,
) {
    let Some((i, manette)) = ecrans.remap else { return };
    if keys.just_pressed(KeyCode::Escape) {
        ecrans.remap = None;
        ecrans.rev += 1;
        return;
    }
    let valeur = if manette {
        gamepads.iter().flat_map(|g| g.get_just_pressed().copied().collect::<Vec<_>>()).find_map(crate::input::nom_bouton)
    } else {
        keys.get_just_pressed().copied().find_map(crate::input::nom_touche)
    };
    let Some(v) = valeur else { return };
    let liste = crate::input::commandes_actuelles();
    let Some((nom, lib, _, _)) = liste.get(i) else { return };
    ecrans.message = Some(match crate::input::affecter(manette, nom, &v) {
        Ok(Some(autre)) => format!("{lib} : {v} (retiré de « {autre} »)."),
        Ok(None) => format!("{lib} : {v}."),
        Err(e) => format!("Impossible d'écrire controls.toml : {e}"),
    });
    commands.insert_resource(crate::input::load_bindings());
    ecrans.remap = None;
    ecrans.rev += 1;
}

/// En entrant sur une page : coque + conteneur vide, sous-vue de départ.
fn entrer(
    mut commands: Commands,
    state: Res<State<AppState>>,
    ui: Res<UiFonts>,
    art: Res<DashArt>,
    mut ecrans: ResMut<Ecrans>,
    mut open: ResMut<OpenLesson>,
    backend: Res<net::Backend>,
    session: Res<net::Session>,
    career: Res<Career>,
    mut launch: ResMut<LaunchRequest>,
    mut dev_lu: Local<bool>,
) {
    let s = *state.get();
    // Outil de dev (lu une seule fois) : ACADEMIE_LECON=<code> [ACADEMIE_QUIZ=1],
    // ACADEMIE_MISSION=<n> ouvrent directement une leçon, un quiz, un briefing.
    let mut dev_mission = None;
    // `entrer` est enregistré une fois PAR écran (une mémoire locale chacun) :
    // le drapeau doit être global, sinon ACADEMIE_MISSION_VOL relançait le vol
    // en arrivant au débriefing.
    static DEV_LU: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let _ = &mut dev_lu;
    if !DEV_LU.swap(true, std::sync::atomic::Ordering::Relaxed) {
        if let Ok(code) = std::env::var("ACADEMIE_LECON") {
            open.0 = Some((code, std::env::var("ACADEMIE_QUIZ").is_ok()));
        }
        dev_mission = std::env::var("ACADEMIE_MISSION").ok().and_then(|v| v.parse::<usize>().ok());
        // ACADEMIE_MISSION_VOL=<n> : lance directement le vol encadré n (sans verrou).
        let vol = std::env::var("ACADEMIE_MISSION_VOL").ok().and_then(|v| v.parse::<usize>().ok());
        if let Some(m) = vol.and_then(|n| missions().get(n).cloned()) {
            launch.0 = Some(PlannedFlight { day: today_epoch_day(), hour: 9, kind: FlightKind::Mission(m.id), plan: None });
        }
    }
    match s {
        AppState::Formation => {
            ecrans.cours = VueCours::Liste;
            ecrans.quiz = None;
            ecrans.message = None;
            // Leçon (ou quiz) demandée depuis le tableau de bord ou la recherche.
            if let Some((code, quiz)) = open.0.take() {
                let lessons = pages::formation_lessons(&backend);
                if let Some(i) = lessons.iter().position(|l| l.code == code) {
                    let pc = parcours(&career, &lessons);
                    if !pc.ouverte(i) {
                        ecrans.message = Some(message_verrou(&pc, &lessons));
                    } else if quiz && pages::quiz_len(&code) > 0 {
                        ecrans.cours = VueCours::Quiz(i);
                        ecrans.quiz = Some(QuizEnCours { reponses: vec![None; pages::quiz_len(&code)], score: None });
                    } else {
                        ecrans.cours = VueCours::Lecon(i);
                    }
                }
            }
        }
        AppState::Mission => {
            ecrans.missions = dev_mission.map(VueMissions::Briefing).unwrap_or(VueMissions::Liste);
        }
        AppState::Carnet => session.fetch_carnet(),
        _ => {}
    }
    ecrans.rev += 1;
    let f = fonts(&ui, &art);
    spawn_shell(&mut commands, &f, &art, s, |c| {
        c.spawn((Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(26.0), ..default() }, Contenu));
    });
}

/// Échap : retour en arrière (sauf si la recherche a la main).
fn echap(
    keys: Res<ButtonInput<KeyCode>>,
    search: Res<SearchState>,
    state: Res<State<AppState>>,
    mut ecrans: ResMut<Ecrans>,
    mut next: ResMut<NextState<AppState>>,
) {
    // Remappage en attente : Échap l'annule seulement (voir `capturer_remap`).
    if !keys.just_pressed(KeyCode::Escape) || search.focused || ecrans.remap.is_some() {
        return;
    }
    match (*state.get(), ecrans.cours, ecrans.missions) {
        (AppState::Formation, VueCours::Quiz(i), _) => ecrans.cours = VueCours::Lecon(i),
        (AppState::Formation, VueCours::Lecon(_), _) => ecrans.cours = VueCours::Liste,
        (AppState::Mission, _, VueMissions::Briefing(_)) => ecrans.missions = VueMissions::Liste,
        _ => {
            next.set(AppState::MainMenu);
            return;
        }
    }
    ecrans.rev += 1;
}

/// Activités planifiables : (libellé, id de mission ou rien pour un vol libre).
fn activites(backend: &net::Backend) -> Vec<(String, Option<String>)> {
    let mut v: Vec<(String, Option<String>)> =
        missions().into_iter().map(|m| (format!("Mission · {}", m.title), Some(m.id))).collect();
    let (_, scenarios, _) = pages::catalog_lists(backend);
    v.extend(scenarios.into_iter().map(|s| (s, None)));
    v
}

fn wrap(v: usize, d: i8, n: usize) -> usize {
    ((v as i64 + d as i64).rem_euclid(n.max(1) as i64)) as usize
}

#[allow(clippy::too_many_arguments)]
fn traiter_actes(
    mut events: EventReader<Act>,
    mut ecrans: ResMut<Ecrans>,
    mut next: ResMut<NextState<AppState>>,
    mut career: ResMut<Career>,
    backend: Res<net::Backend>,
    session: Res<net::Session>,
    mut opts: ResMut<GameOptions>,
    mut gfx: ResMut<Graphics>,
    mut sel: ResMut<Selection>,
    mut launch: ResMut<LaunchRequest>,
    mut cours: ResMut<CoursOuvert>,
    mut demandee: ResMut<crate::espace_instructeur::SituationDemandee>,
) {
    for a in events.read() {
        let lessons = pages::formation_lessons(&backend);
        let pc = parcours(&career, &lessons);
        ecrans.message = None;
        // Leçon, quiz ou salle d'une leçon verrouillée : on explique quoi finir d'abord.
        let verrou = match *a {
            Act::OuvrirLecon(i) | Act::OuvrirQuiz(i) | Act::AssisterCours(i) | Act::LeconVerrouillee(i) => !pc.ouverte(i),
            _ => false,
        };
        if verrou {
            ecrans.message = Some(message_verrou(&pc, &lessons));
            ecrans.cours = VueCours::Liste;
            ecrans.rev += 1;
            continue;
        }
        match *a {
            Act::OuvrirLecon(i) | Act::LeconVerrouillee(i) => ecrans.cours = VueCours::Lecon(i),
            Act::ChoisirModule(k) => ecrans.module = Some(k),
            Act::RetourCours => ecrans.cours = VueCours::Liste,
            Act::AssisterCours(i) => {
                if let Some(l) = lessons.get(i) {
                    cours.0 = Some(l.code.clone());
                    next.set(AppState::Cours);
                }
            }
            Act::OuvrirQuiz(i) => {
                let n = lessons.get(i).map(|l| pages::quiz_len(&l.code)).unwrap_or(0);
                ecrans.quiz = Some(QuizEnCours { reponses: vec![None; n], score: None });
                ecrans.cours = VueCours::Quiz(i);
            }
            Act::Repondre(q, c) => {
                if let Some(quiz) = ecrans.quiz.as_mut().filter(|z| z.score.is_none()) {
                    if let Some(r) = quiz.reponses.get_mut(q) {
                        *r = Some(c);
                    }
                }
            }
            Act::ValiderQuiz => {
                let VueCours::Quiz(i) = ecrans.cours else { continue };
                let Some(l) = lessons.get(i) else { continue };
                let questions = pages::quiz_for(&l.code);
                let Some(quiz) = ecrans.quiz.as_mut() else { continue };
                if quiz.reponses.iter().any(Option::is_none) {
                    continue;
                }
                let bonnes = quiz.reponses.iter().zip(&questions).filter(|(r, q)| **r == Some(q.correct)).count();
                let score = (100 * bonnes / questions.len().max(1)) as u32;
                quiz.score = Some(score);
                // Correction officielle côté serveur (si connecté) + suivi local.
                session.submit_quiz(&l.code, quiz.reponses.iter().map(|r| r.unwrap_or(0) as i32).collect());
                career.record_quiz(&l.code, score);
            }
            Act::RecommencerQuiz => {
                if let Some(quiz) = ecrans.quiz.as_mut() {
                    quiz.reponses.iter_mut().for_each(|r| *r = None);
                    quiz.score = None;
                }
            }
            Act::OuvrirMission(i) => ecrans.missions = VueMissions::Briefing(i),
            Act::RetourMissions => ecrans.missions = VueMissions::Liste,
            Act::DemarrerMission(i) | Act::PlanifierMission(i) => {
                // Programme guidé : vol précédent validé et cours liés réussis.
                if let Some(v) = verrou_mission(&career, i, &|c| titre_lecon(&lessons, c)) {
                    ecrans.message = Some(v);
                    ecrans.missions = VueMissions::Briefing(i);
                    ecrans.rev += 1;
                    continue;
                }
                if let Act::PlanifierMission(_) = *a {
                    ecrans.plan.activite = i;
                    next.set(AppState::Planner);
                } else if let Some(m) = missions().get(i) {
                    launch.0 = Some(PlannedFlight { day: today_epoch_day(), hour: 9, kind: FlightKind::Mission(m.id.clone()), plan: None });
                }
            }
            Act::PlanActivite(d) => ecrans.plan.activite = wrap(ecrans.plan.activite, d, activites(&backend).len()),
            Act::PlanAvion(d) => ecrans.plan.avion = wrap(ecrans.plan.avion, d, pages::catalog_lists(&backend).0.len()),
            Act::PlanJour(d) => ecrans.plan.jour = (ecrans.plan.jour + d as i64).clamp(0, 13),
            Act::PlanHeure(d) => ecrans.plan.heure = (ecrans.plan.heure as i64 + d as i64).clamp(6, 20) as u32,
            Act::PlanItineraire(d) => {
                let v = &mut ecrans.plan.vol;
                let i = wrap(v.itineraire, d, crate::plan_vol::ITINERAIRES.len());
                v.choisir_itineraire(i);
            }
            Act::PlanAltitude(d) => {
                let v = &mut ecrans.plan.vol;
                v.altitude_ft = (v.altitude_ft + 500.0 * d as f32).clamp(1500.0, 9500.0);
            }
            Act::PlanCarburant(d) => {
                let (code, _) = avion_du_plan(&backend, &ecrans.plan);
                let cap = crate::fleet::aircraft(&code).fuel_capacity_l;
                let v = &mut ecrans.plan.vol;
                // Pas de 10 L ; le dernier cran fait le plein complet.
                v.carburant_l = ((v.carburant_l / 10.0).round() * 10.0 + 10.0 * d as f32).clamp(20.0, cap);
            }
            Act::RetirerPoint => ecrans.plan.vol.retirer_point(),
            Act::EffacerRoute => {
                let v = &mut ecrans.plan.vol;
                v.route.clear();
                v.itineraire = crate::plan_vol::ROUTE_LIBRE;
            }
            Act::OngletCarte(o) => ecrans.onglet = o,
            Act::AtlasPays(d) => {
                ecrans.atlas_pays = wrap(ecrans.atlas_pays, d, crate::atlas::PAYS.len() + 1);
                ecrans.atlas_ad = None;
            }
            Act::AtlasAerodrome(i) => ecrans.atlas_ad = crate::atlas::donnees().aerodromes.get(i).map(|a| a.ident.clone()),
            Act::PlanPassagers(d) => {
                let v = &mut ecrans.plan.vol;
                v.passagers = (v.passagers as i32 + d as i32).clamp(0, 3) as u32;
            }
            Act::Planifier => {
                let acts = activites(&backend);
                let Some((label, id)) = acts.get(ecrans.plan.activite).cloned() else { continue };
                let kind = match id {
                    Some(id) => {
                        let verrou = missions()
                            .iter()
                            .position(|m| m.id == id)
                            .and_then(|i| verrou_mission(&career, i, &|c| titre_lecon(&lessons, c)));
                        if let Some(v) = verrou {
                            ecrans.message = Some(v);
                            ecrans.rev += 1;
                            continue;
                        }
                        FlightKind::Mission(id)
                    }
                    None => {
                        let (al, ac) = pages::catalog_lists(&backend)
                            .0
                            .get(ecrans.plan.avion)
                            .cloned()
                            .unwrap_or_else(|| ("Diam's PI 01".into(), "C172".into()));
                        FlightKind::Free { aircraft_code: ac, aircraft_label: al, scenario: label }
                    }
                };
                // Plan de vol refusé tant qu'une vérification bloque (§5.5).
                let (_, verifs) = verifier_plan(&backend, &ecrans.plan);
                if !crate::plan_vol::valide(&verifs) {
                    continue;
                }
                career.plan_flight(PlannedFlight {
                    day: today_epoch_day() + ecrans.plan.jour,
                    hour: ecrans.plan.heure,
                    kind,
                    plan: Some(vol_du_plan(&ecrans.plan, avion_du_plan(&backend, &ecrans.plan).1)),
                });
            }
            Act::ChoisirAvion(i) => sel.aircraft_idx = i,
            Act::ChoisirScenario(i) => sel.scenario_idx = i,
            Act::Decoller => {
                let (aircraft, scenarios, _) = pages::catalog_lists(&backend);
                let (al, ac) = aircraft.get(sel.aircraft_idx).cloned().unwrap_or_else(|| ("Diam's PI 01".into(), "C172".into()));
                let sc = scenarios.get(sel.scenario_idx).cloned().unwrap_or_default();
                launch.0 = Some(PlannedFlight {
                    day: today_epoch_day(),
                    hour: 9,
                    kind: FlightKind::Free { aircraft_code: ac, aircraft_label: al, scenario: sc },
                    plan: None,
                });
            }
            Act::BasculerSon => opts.sound_on = !opts.sound_on,
            Act::VolerSituation(i) => {
                if let Some(s) = crate::espace_instructeur::situations().into_iter().nth(i) {
                    demandee.0 = Some(s.chemin);
                    launch.0 = Some(PlannedFlight {
                        day: today_epoch_day(),
                        hour: 9,
                        kind: FlightKind::Free { aircraft_code: "C172".into(), aircraft_label: "Diam's PI 01".into(), scenario: s.titre },
                        plan: None,
                    });
                }
            }
            Act::ModifierMission(i) => {
                ecrans.message = Some(match crate::espace_instructeur::copier_pour_modifier(i) {
                    Ok(c) => {
                        let _ = crate::espace_instructeur::ouvrir(&c);
                        format!("Ouvert dans l'éditeur : {}. Enregistre, puis « Recharger les missions ».", c.display())
                    }
                    Err(e) => format!("Impossible de copier la mission : {e}"),
                });
                ecrans.rev += 1;
            }
            Act::NouvelleMission => {
                ecrans.message = Some(match crate::espace_instructeur::nouvelle_mission() {
                    Ok(c) => {
                        let _ = crate::espace_instructeur::ouvrir(&c);
                        format!("Modèle créé et ouvert : {}. Enregistre, puis « Recharger les missions ».", c.display())
                    }
                    Err(e) => format!("Impossible de créer la mission : {e}"),
                });
                ecrans.rev += 1;
            }
            Act::RechargerMissions => {
                let erreurs = crate::career::recharger_missions();
                ecrans.message = Some(if erreurs.is_empty() {
                    format!("{} missions chargées, aucune erreur.", crate::career::missions().len())
                } else {
                    format!("{} missions chargées. Fichiers ignorés :\n{}", crate::career::missions().len(), erreurs.join("\n"))
                });
                ecrans.rev += 1;
            }
            Act::OuvrirDossier(k) => {
                let d = if k == 0 { crate::situation::dossier() } else { crate::career::dossier_missions() };
                let _ = std::fs::create_dir_all(&d);
                let _ = crate::espace_instructeur::ouvrir(&d);
            }
            Act::Remapper(i, manette) => {
                ecrans.remap = Some((i, manette));
                ecrans.rev += 1;
            }
            Act::CommandesParDefaut => {
                ecrans.remap = None;
                ecrans.message = Some(match crate::input::reinitialiser_commandes() {
                    Ok(()) => "Commandes remises par défaut.".to_string(),
                    Err(e) => format!("Impossible d'écrire controls.toml : {e}"),
                });
                ecrans.rev += 1;
            }
            Act::BasculerMeteoReelle => opts.meteo_reelle = !opts.meteo_reelle,
            Act::ChangerRegionDepart => {
                let regions = crate::region::regions_pretes();
                let actuelle = crate::region::region_choisie();
                let i = regions.iter().position(|(id, _)| *id == actuelle).map_or(0, |i| (i + 1) % regions.len().max(1));
                if let Some((id, nom)) = regions.get(i) {
                    ecrans.message = Some(match crate::region::choisir_region_depart(id) {
                        Ok(()) if *id == crate::region::r().id => format!("Départ : {nom}."),
                        Ok(()) => format!("Départ : {nom} — pris en compte au prochain lancement du jeu."),
                        Err(e) => format!("Impossible d'enregistrer la région : {e}"),
                    });
                }
                ecrans.rev += 1;
            }
            Act::BasculerPilote => {
                let femme = !career.pilote_femme;
                career.choisir_pilote(femme);
            }
            Act::ChangerGraphismes => gfx.preset = gfx.preset.next(),
            Act::Compte => {
                if session.is_authed() {
                    session.logout();
                    next.set(AppState::Accueil);
                } else {
                    next.set(AppState::Login);
                }
            }
            Act::ActualiserCarnet => session.fetch_carnet(),
        }
        ecrans.rev += 1;
    }
}

/// Reconstruit le contenu quand l'état de la page change.
fn reconstruire(
    mut commands: Commands,
    state: Res<State<AppState>>,
    ecrans: Res<Ecrans>,
    q: Query<Entity, With<Contenu>>,
    ui: Res<UiFonts>,
    art: Res<DashArt>,
    d: Donnees,
    mut sig: Local<String>,
) {
    let Ok(root) = q.get_single() else { return };
    // Le carnet arrive du serveur en tâche de fond : sa forme fait partie de la signature.
    let carnet = if *state.get() == AppState::Carnet { format!("{:?}", d.session.carnet()).len() } else { 0 };
    let s = format!("{root:?}/{}/{}/{}/{}", ecrans.rev, d.career.is_changed(), carnet, d.session.is_authed());
    if *sig == s {
        return;
    }
    *sig = s;
    let f = fonts(&ui, &art);
    commands.entity(root).despawn_descendants().with_children(|c| match *state.get() {
        AppState::Formation => match ecrans.cours {
            VueCours::Liste => page_cours(c, &f, &art, &d),
            VueCours::Lecon(i) => page_lecon(c, &f, &art, &d, i),
            VueCours::Quiz(i) => page_quiz(c, &f, &d, i, ecrans.quiz.as_ref()),
        },
        AppState::Mission => match ecrans.missions {
            VueMissions::Liste => page_missions(c, &f, &art, &d),
            VueMissions::Briefing(i) => page_briefing(c, &f, &art, &d, i),
        },
        AppState::Debrief => page_debrief(c, &f, &d),
        AppState::Planner => page_planifier(c, &f, &art, &d, ecrans.plan.clone()),
        AppState::Carnet => page_carnet(c, &f, &art, &d),
        AppState::Options => page_parametres(c, &f, &d),
        AppState::Selection => page_vol_libre(c, &f, &art, &d),
        AppState::Instructeur => page_instructeur(c, &f, &art, &d),
        _ => {}
    });
}

// ---------------------------------------------------------------------------
// Briques communes (styles du site Alpha).
// ---------------------------------------------------------------------------
#[derive(Clone, Copy)]
enum Ton {
    Ok,
    Attention,
    Info,
    Neutre,
}

impl Ton {
    fn couleurs(self) -> (Color, Color) {
        match self {
            Ton::Ok => (GREEN, GREEN_BG),
            Ton::Attention => (AMBER, AMBER_BG),
            Ton::Info => (SOFT, PILL),
            Ton::Neutre => (FAINT, INPUT),
        }
    }
}

fn court(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>().trim_end())
    }
}

/// Titre de page (+ icône dorée facultative) et sous-titre.
fn entete(c: &mut ChildBuilder, f: &Fonts, icone: Option<(&DashArt, &str)>, titre: &str, sous_titre: &str) {
    c.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(16.0), ..default() }).with_children(|r| {
        if let Some((art, i)) = icone {
            r.spawn((
                Node {
                    width: Val::Px(52.0),
                    height: Val::Px(52.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(ACTIVE_BG),
                BorderRadius::all(Val::Px(14.0)),
            ))
            .with_children(|b| dashboard::icon(b, art.img(i), 26.0, GOLD));
        }
        r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() }).with_children(|col| {
            text(col, titre, f.b(30.0), WHITE);
            if !sous_titre.is_empty() {
                text(col, sous_titre, f.r(17.0), MUTED);
            }
        });
    });
}

/// Lien de retour « ← … » (doré, police complète pour la flèche).
fn retour(c: &mut ChildBuilder, f: &Fonts, label: &str, action: DashAction) {
    c.spawn(Node::default()).with_children(|r| {
        r.spawn((Button, Node::default(), BackgroundColor(Color::NONE), action))
            .with_children(|b| text(b, &format!("← {label}"), f.r(16.0), GOLD));
    });
}

/// Code en police mono dans un cadre (« AE01 »).
fn badge(p: &mut ChildBuilder, f: &Fonts, code: &str) {
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(9.0), Val::Px(3.0)), border: UiRect::all(Val::Px(1.0)), flex_shrink: 0.0, ..default() },
        BackgroundColor(INPUT),
        BorderColor(LINE),
        BorderRadius::all(Val::Px(6.0)),
    ))
    .with_children(|b| text(b, code, f.m(14.0), MUTED));
}

/// Pastille d'état (point + libellé).
fn etat(p: &mut ChildBuilder, f: &Fonts, label: &str, ton: Ton) {
    let (fg, bg) = ton.couleurs();
    p.spawn((
        Node {
            align_items: AlignItems::Center,
            column_gap: Val::Px(7.0),
            padding: UiRect::axes(Val::Px(11.0), Val::Px(4.0)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(bg),
        BorderRadius::MAX,
    ))
    .with_children(|b| {
        pill_dot(b, 6.0, fg);
        text(b, label, f.b(13.0), fg);
    });
}

/// Puce d'information grise (« 4 objectifs », « Lecture ~3 min »).
fn puce(p: &mut ChildBuilder, f: &Fonts, label: &str) {
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(9.0), Val::Px(3.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
        BackgroundColor(INPUT),
        BorderColor(LINE),
        BorderRadius::all(Val::Px(6.0)),
    ))
    .with_children(|b| text(b, label, f.r(13.0), MUTED));
}

/// Bouton : plein (or) ou contour.
fn bouton(p: &mut ChildBuilder, f: &Fonts, label: &str, action: DashAction, plein: bool) {
    let (bg, hover, border, color) = if plein { (GOLD, GOLD_HOVER, GOLD, INK) } else { (Color::NONE, HOVER_BG, LINE, SOFT) };
    p.spawn((
        Button,
        Node {
            padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)),
            border: UiRect::all(Val::Px(1.0)),
            justify_content: JustifyContent::Center,
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(bg),
        BorderColor(border),
        BorderRadius::all(Val::Px(8.0)),
        Hover { base: bg, hover },
        action,
    ))
    .with_children(|b| text(b, label, f.b(16.0), color));
}

/// Carte cliquable (survol plus clair).
fn carte_cliquable(p: &mut ChildBuilder, action: DashAction, bordure: Color, contenu: impl FnOnce(&mut ChildBuilder)) {
    p.spawn((
        Button,
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(10.0),
            padding: UiRect::all(Val::Px(18.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor(bordure),
        BorderRadius::all(Val::Px(14.0)),
        Hover { base: PANEL, hover: HOVER_BG },
        action,
    ))
    .with_children(contenu);
}

/// Carte d'en-tête avec liseré doré en haut (comme la page Module d'Alpha).
fn couverture(c: &mut ChildBuilder, contenu: impl FnOnce(&mut ChildBuilder)) {
    c.spawn((
        Node { border: UiRect::all(Val::Px(1.0)), flex_shrink: 0.0, ..default() },
        BackgroundColor(PANEL),
        BorderColor(LINE),
        BorderRadius::all(Val::Px(18.0)),
    ))
    .with_children(|o| {
        o.spawn((
            Node {
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(14.0),
                padding: UiRect::axes(Val::Px(28.0), Val::Px(26.0)),
                border: UiRect::top(Val::Px(3.0)),
                ..default()
            },
            BorderColor(GOLD),
            BorderRadius::all(Val::Px(17.0)),
        ))
        .with_children(contenu);
    });
}

/// Section : titre en capitales + carte.
fn section(c: &mut ChildBuilder, f: &Fonts, titre: &str, contenu: impl FnOnce(&mut ChildBuilder)) {
    c.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|col| {
        section_header(col, f, titre, None);
        col.spawn(card(UiRect::all(Val::Px(22.0)))).with_children(|k| {
            k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(12.0), ..default() }).with_children(contenu);
        });
    });
}

fn ligne(p: &mut ChildBuilder, contenu: impl FnOnce(&mut ChildBuilder)) {
    p.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(10.0), flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(8.0), ..default() })
        .with_children(contenu);
}

fn espace(p: &mut ChildBuilder) {
    p.spawn(Node { flex_grow: 1.0, ..default() });
}

/// Barre de progression.
fn barre(p: &mut ChildBuilder, pct: f32) {
    p.spawn((Node { width: Val::Percent(100.0), height: Val::Px(10.0), ..default() }, BackgroundColor(TRACK), BorderRadius::all(Val::Px(5.0))))
        .with_children(|t| {
            t.spawn((
                Node { width: Val::Percent(pct.clamp(0.0, 100.0)), height: Val::Percent(100.0), ..default() },
                BackgroundColor(GOLD),
                BorderRadius::all(Val::Px(5.0)),
            ));
        });
}

/// État d'une leçon (libellé de la pastille).
fn etat_lecon(career: &Career, code: &str) -> (String, Ton) {
    if pages::quiz_len(code) == 0 {
        ("Lecture".into(), Ton::Neutre)
    } else if career.quiz_passed(code) {
        ("Validée".into(), Ton::Ok)
    } else if let Some(s) = career.quiz_score(code) {
        (format!("En cours · {s} %"), Ton::Attention)
    } else {
        ("À faire".into(), Ton::Info)
    }
}

/// Titre d'une leçon d'après son code (le code s'il est inconnu).
fn titre_lecon(lessons: &[net::LessonDto], code: &str) -> String {
    lessons.iter().find(|l| l.code == code).map(|l| l.title.clone()).unwrap_or_else(|| code.to_string())
}

/// Bandeau ambre du message en cours (leçon ou vol verrouillé…).
fn bandeau_message(c: &mut ChildBuilder, f: &Fonts, d: &Donnees) {
    if let Some(m) = &d.ecrans_etat.message {
        c.spawn((
            Node { padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
            BackgroundColor(AMBER_BG),
            BorderColor(AMBER),
            BorderRadius::all(Val::Px(12.0)),
        ))
        .with_children(|k| text(k, m, f.b(16.0), AMBER));
    }
}

fn code_mission(i: usize) -> String {
    format!("M{:02}", i + 1)
}

// ---------------------------------------------------------------------------
// Cours théoriques (Curriculum).
// ---------------------------------------------------------------------------
/// Nœud cliquable du graphe des modules.
#[derive(Component)]
struct NoeudModule(usize);

/// Étiquette d'un module du graphe (visible au survol de son nœud).
#[derive(Component)]
struct EtiquetteModule {
    k: usize,
    toujours: bool,
}

/// Affiche l'étiquette d'un module quand la souris passe sur son nœud.
fn survol_modules(noeuds: Query<(&NoeudModule, &Interaction)>, mut etiquettes: Query<(&EtiquetteModule, &mut Visibility)>) {
    let survole = noeuds.iter().find(|(_, i)| **i != Interaction::None).map(|(n, _)| n.0);
    for (e, mut v) in &mut etiquettes {
        let voir = e.toujours || survole == Some(e.k);
        v.set_if_neq(if voir { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Modules dans l'ordre du programme.
fn modules_du_programme(lessons: &[net::LessonDto]) -> Vec<String> {
    let mut modules: Vec<String> = Vec::new();
    for l in lessons {
        if !modules.contains(&l.module) {
            modules.push(l.module.clone());
        }
    }
    modules
}

/// Parcours guidé : les leçons s'ouvrent dans l'ordre du programme ; la
/// suivante s'ouvre quand le quiz de la précédente est réussi (70 %). Une
/// leçon sans quiz ne bloque pas. Dev : `ACADEMIE_PARCOURS_LIBRE=1` ouvre tout.
pub(crate) struct Parcours {
    ouvertes: Vec<bool>,
    /// Prochaine leçon à valider (aucune : programme terminé).
    pub(crate) suivante: Option<usize>,
}

impl Parcours {
    pub(crate) fn ouverte(&self, i: usize) -> bool {
        self.ouvertes.get(i).copied().unwrap_or(false)
    }
}

pub(crate) fn parcours(career: &Career, lessons: &[net::LessonDto]) -> Parcours {
    let libre = std::env::var("ACADEMIE_PARCOURS_LIBRE").is_ok();
    let mut suivante = None;
    let ouvertes = lessons
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let ouverte = libre || suivante.is_none();
            let validee = pages::quiz_len(&l.code) == 0 || career.quiz_passed(&l.code);
            if !validee && suivante.is_none() {
                suivante = Some(i);
            }
            ouverte
        })
        .collect();
    Parcours { ouvertes, suivante }
}

fn message_verrou(pc: &Parcours, lessons: &[net::LessonDto]) -> String {
    match pc.suivante.and_then(|i| lessons.get(i)) {
        Some(l) => format!("Parcours guidé : termine d'abord « {} » (quiz réussi à 70 %) pour débloquer la suite.", l.title),
        None => "Cette leçon n'est pas encore ouverte.".to_string(),
    }
}

/// Module de la prochaine leçon (tous terminés : le nombre de modules).
fn module_en_cours(pc: &Parcours, lessons: &[net::LessonDto], modules: &[String]) -> usize {
    pc.suivante
        .and_then(|i| lessons.get(i))
        .and_then(|l| modules.iter().position(|m| *m == l.module))
        .unwrap_or(modules.len())
}

/// Avancement d'un module : (quiz validés, quiz du module).
fn avancement(career: &Career, lessons: &[net::LessonDto], module: &str) -> (usize, usize) {
    let quiz: Vec<_> = lessons.iter().filter(|l| l.module == module && pages::quiz_len(&l.code) > 0).collect();
    (quiz.iter().filter(|l| career.quiz_passed(&l.code)).count(), quiz.len())
}

fn page_cours(c: &mut ChildBuilder, f: &Fonts, art: &DashArt, d: &Donnees) {
    use crate::graphe_modules::{foyer_frac, position, FOND, H, W};
    let lessons = pages::formation_lessons(&d.backend);
    entete(c, f, Some((art, "icon_book")),
        "Cours théoriques — Pilote privé",
        "Chaque orbite est un module ; au centre, la licence. Choisis un module, lis ses leçons, valide leurs quiz (70 % requis).",
    );

    let modules = modules_du_programme(&lessons);
    let n = modules.len();
    let etats: Vec<(usize, usize)> = modules.iter().map(|m| avancement(&d.career, &lessons, m)).collect();
    let pc = parcours(&d.career, &lessons);
    // Module en cours = celui de la prochaine leçon du parcours.
    let en_cours = module_en_cours(&pc, &lessons, &modules);
    let fini = |k: usize| k < en_cours;
    let ouvert = |k: usize| lessons.iter().position(|l| l.module == modules[k]).is_some_and(|i| pc.ouverte(i));
    let choisi = d.ecrans_etat.module.filter(|&k| k < n).unwrap_or(en_cours.min(n.saturating_sub(1)));

    // Message du parcours (leçon verrouillée…).
    bandeau_message(c, f, d);

    // Reprendre là où l'on en est.
    c.spawn(card(UiRect::all(Val::Px(20.0)))).with_children(|k| {
        ligne(k, |r| {
            match pc.suivante.and_then(|i| lessons.get(i).map(|l| (i, l))) {
                Some((i, l)) => {
                    r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() }).with_children(|col| {
                        ligne(col, |t| {
                            etat(t, f, "PROCHAINE ÉTAPE", Ton::Attention);
                            text(t, &format!("{} · leçon {} / {}", pages::module_label(&l.module), i + 1, lessons.len()), f.r(14.0), MUTED);
                        });
                        text(col, &l.title, f.b(22.0), WHITE);
                    });
                    espace(r);
                    bouton(r, f, "Reprendre  →", act(Act::OuvrirLecon(i)), true);
                }
                None => {
                    etat(r, f, "PROGRAMME TERMINÉ", Ton::Ok);
                    text(r, "Tous les quiz sont validés : bravo, tu as parcouru toute la théorie.", f.b(17.0), WHITE);
                }
            }
        });
    });
    let valides: usize = etats.iter().map(|e| e.0).sum();
    let total: usize = etats.iter().map(|e| e.1).sum();
    let fond = Color::srgb(FOND[0], FOND[1], FOND[2]);
    let a_venir = Color::srgb(0.10, 0.14, 0.26);
    let bord_a_venir = Color::srgb(0.70, 0.75, 0.86);
    let foyer_px = foyer_frac() * Vec2::new(W as f32, H as f32);

    // --- Le graphe. ---
    c.spawn((
        Node { flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(20.0)), row_gap: Val::Px(8.0), border: UiRect::all(Val::Px(1.0)), ..default() },
        BackgroundColor(fond.with_alpha(0.42)),
        BorderColor(LINE),
        BorderRadius::all(Val::Px(18.0)),
    ))
    .with_children(|k| {
        ligne(k, |r| {
            text(r, &format!("{n} modules"), f.m(15.0), MUTED);
            espace(r);
            text(r, &format!("{valides} / {total} quiz validés"), f.m(15.0), MUTED);
        });
        k.spawn((
            Node { width: Val::Percent(100.0), aspect_ratio: Some(W as f32 / H as f32), ..default() },
            ImageNode::new(d.graphe.image.clone()),
        ))
        .with_children(|g| {
            // Le foyer : la licence.
            let fo = foyer_frac();
            g.spawn(Node {
                position_type: PositionType::Absolute,
                right: Val::Percent(100.0 - fo.x * 100.0 + 1.6),
                top: Val::Percent(fo.y * 100.0 - 10.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                ..default()
            })
            .with_children(|t| {
                text(t, "F₁", f.b(20.0), WHITE);
                text(t, "Licence PPL", f.b(14.0), GOLD);
            });
            for (k, m) in modules.iter().enumerate() {
                let p = position(k, n);
                let (x, y) = (100.0 * p.x / W as f32, 100.0 * p.y / H as f32);
                let (ok, tot) = etats[k];
                let verrouille = !ouvert(k);
                let (fond_n, bord, taille) = if fini(k) {
                    (GOLD, GOLD, 34.0)
                } else if k == en_cours {
                    (fond, GOLD, 38.0)
                } else if verrouille {
                    (Color::srgb(0.05, 0.07, 0.13), Color::srgb(0.28, 0.32, 0.42), 30.0)
                } else {
                    (a_venir, bord_a_venir, 32.0)
                };
                let taille = if k == choisi { taille + 10.0 } else { taille };
                g.spawn((
                    Button,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(x),
                        top: Val::Percent(y),
                        width: Val::Px(taille),
                        height: Val::Px(taille),
                        margin: UiRect { left: Val::Px(-taille / 2.0), top: Val::Px(-taille / 2.0), ..default() },
                        border: UiRect::all(Val::Px(if k == choisi { 5.0 } else { 3.5 })),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(fond_n),
                    BorderColor(bord),
                    BorderRadius::MAX,
                    Hover { base: fond_n, hover: GOLD_HOVER },
                    act(Act::ChoisirModule(k)),
                    NoeudModule(k),
                ))
                .with_children(|b| {
                    let coul = if fini(k) { INK } else if verrouille { FAINT } else { WHITE };
                    text(b, &format!("{}", k + 1), f.b(if k == choisi { 17.0 } else { 14.0 }), coul);
                });
                // L'avion de l'élève, posé sur le module en cours.
                if k == en_cours {
                    g.spawn(Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(x),
                        top: Val::Percent(y),
                        margin: UiRect { left: Val::Px(16.0), top: Val::Px(-46.0), ..default() },
                        ..default()
                    })
                    .with_children(|a| dashboard::icon(a, art.img("icon_plane"), 30.0, GOLD));
                }
                // Étiquette au survol, du côté opposé au foyer.
                let dehors = (p - foyer_px).normalize_or(Vec2::NEG_X);
                let mut e = Node {
                    position_type: PositionType::Absolute,
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                };
                let ecart = 2.4;
                if dehors.x < -0.3 {
                    e.right = Val::Percent(100.0 - x + ecart);
                    e.align_items = AlignItems::FlexEnd;
                } else {
                    e.left = Val::Percent(x + ecart);
                }
                e.top = Val::Percent(y + if dehors.y < -0.3 { -6.5 } else if dehors.y > 0.3 { 1.0 } else { -2.8 });
                g.spawn((
                    e,
                    BackgroundColor(fond),
                    BorderColor(GOLD),
                    BorderRadius::all(Val::Px(8.0)),
                    GlobalZIndex(5),
                    Visibility::Hidden,
                    EtiquetteModule { k, toujours: false },
                ))
                .with_children(|t| {
                    let couleur = if k == choisi { GOLD } else { Color::srgb(0.80, 0.84, 0.92) };
                    text(t, pages::module_label(m), f.b(15.0), couleur);
                    let detail = if verrouille {
                        "verrouillé".to_string()
                    } else if tot == 0 {
                        "lecture".to_string()
                    } else {
                        format!("{ok}/{tot} quiz")
                    };
                    text(t, &detail, f.m(12.0), FAINT);
                });
            }
        });
        // Légende.
        ligne(k, |r| {
            for (coul, bord, lib) in [
                (GOLD, GOLD, "Terminé"),
                (fond, GOLD, "En cours"),
                (a_venir, bord_a_venir, "Ouvert"),
                (Color::srgb(0.05, 0.07, 0.13), Color::srgb(0.28, 0.32, 0.42), "Verrouillé"),
            ] {
                r.spawn((
                    Node { width: Val::Px(16.0), height: Val::Px(16.0), border: UiRect::all(Val::Px(3.0)), ..default() },
                    BackgroundColor(coul),
                    BorderColor(bord),
                    BorderRadius::MAX,
                ));
                text(r, lib, f.r(14.0), MUTED);
            }
            espace(r);
            text(r, "Clique sur un module pour voir ses leçons", f.r(14.0), FAINT);
        });
    });

    // --- Les leçons du module choisi. ---
    let Some(m) = modules.get(choisi) else { return };
    let liste: Vec<(usize, &net::LessonDto)> = lessons.iter().enumerate().filter(|(_, l)| &l.module == m).collect();
    ligne(c, |r| {
        badge(r, f, &format!("MODULE {}", choisi + 1));
        text(r, pages::module_label(m), f.b(24.0), WHITE);
        espace(r);
        let nb = liste.len();
        text(r, &format!("{nb} leçon{} · {}/{} quiz validés", if nb > 1 { "s" } else { "" }, etats[choisi].0, etats[choisi].1), f.m(14.0), MUTED);
    });
    c.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(18.0), row_gap: Val::Px(18.0), align_items: AlignItems::FlexStart, ..default() })
        .with_children(|grille| {
            for (i, l) in liste {
                let (lib, ton) = if pc.ouverte(i) { etat_lecon(&d.career, &l.code) } else { ("Verrouillée".into(), Ton::Neutre) };
                let (action, bordure) = if !pc.ouverte(i) {
                    (act(Act::LeconVerrouillee(i)), Color::srgb(0.16, 0.20, 0.30))
                } else if pc.suivante == Some(i) {
                    (act(Act::OuvrirLecon(i)), GOLD)
                } else {
                    (act(Act::OuvrirLecon(i)), LINE)
                };
                let titre_coul = if pc.ouverte(i) { WHITE } else { FAINT };
                grille
                    .spawn(Node { width: Val::Percent(31.5), min_width: Val::Px(320.0), flex_grow: 1.0, flex_direction: FlexDirection::Column, ..default() })
                    .with_children(|col| {
                        carte_cliquable(col, action, bordure, |k| {
                            ligne(k, |r| {
                                dashboard::icon(r, art.img("icon_book"), 16.0, MUTED);
                                badge(r, f, &lesson_badge(&lessons, i));
                                espace(r);
                                if pc.suivante == Some(i) {
                                    etat(r, f, "PROCHAINE ÉTAPE", Ton::Attention);
                                } else {
                                    etat(r, f, &lib, ton);
                                }
                            });
                            text(k, &l.title, f.b(18.0), titre_coul);
                            let resume = l.summary.as_deref().or(l.content.as_deref()).unwrap_or("");
                            text(k, &court(resume, 120), f.r(14.0), MUTED);
                        });
                    });
            }
        });
}

// ---------------------------------------------------------------------------
// Leçon (Module).
// ---------------------------------------------------------------------------
fn page_lecon(c: &mut ChildBuilder, f: &Fonts, art: &DashArt, d: &Donnees, i: usize) {
    let lessons = pages::formation_lessons(&d.backend);
    let Some(l) = lessons.get(i) else { return };
    let contenu = l.content.as_deref().or(l.summary.as_deref()).unwrap_or("");
    let n_quiz = pages::quiz_len(&l.code);
    let minutes = (contenu.split_whitespace().count() / 180).max(1);
    let (lib, ton) = etat_lecon(&d.career, &l.code);

    retour(c, f, "Cours théoriques", act(Act::RetourCours));
    couverture(c, |k| {
        ligne(k, |r| {
            badge(r, f, &lesson_badge(&lessons, i));
            text(r, &format!("{} · Théorie PPL", pages::module_label(&l.module)), f.r(15.0), MUTED);
            etat(r, f, &lib, ton);
        });
        text(k, &l.title, f.b(32.0), WHITE);
        if let Some(s) = l.summary.as_deref().filter(|s| *s != contenu) {
            text(k, s, f.r(17.0), MUTED);
        }
        ligne(k, |r| {
            puce(r, f, &format!("Lecture ~{minutes} min"));
            puce(r, f, &if n_quiz > 0 { format!("Quiz : {n_quiz} question{}", if n_quiz > 1 { "s" } else { "" }) } else { "Sans quiz".into() });
            if l.scenario_code.is_some() {
                puce(r, f, "Exercice en vol associé");
            }
        });
    });

    ligne(c, |r| {
        bouton(r, f, "▶  Assister au cours en salle", act(Act::AssisterCours(i)), true);
        text(r, "Scène de classe : l'instructeur présente la leçon au tableau (voix + sous-titres).", f.r(13.0), MUTED);
    });

    section(c, f, "CONTENU DU COURS", |k| text(k, contenu, f.r(18.0), SOFT));

    if let Some(scn) = &l.scenario_code {
        section(c, f, "EXERCICE PRATIQUE", |k| {
            ligne(k, |r| {
                dashboard::icon(r, art.img("icon_route"), 22.0, GOLD);
                r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() }).with_children(|col| {
                    text(col, "Mets ce cours en pratique en vol", f.b(16.0), WHITE);
                    text(col, &format!("Scénario associé : {scn}"), f.r(14.0), MUTED);
                });
                espace(r);
                bouton(r, f, "Voir les vols encadrés", DashAction::Go(AppState::Mission), false);
            });
        });
    }

    section(c, f, "QUIZ DE VALIDATION", |k| {
        if n_quiz == 0 {
            text(k, "Pas de quiz pour cette leçon : la lecture suffit.", f.r(16.0), MUTED);
            return;
        }
        ligne(k, |r| {
            r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() }).with_children(|col| {
                text(col, &format!("{n_quiz} question{} · réussite à partir de 70 %", if n_quiz > 1 { "s" } else { "" }), f.b(16.0), WHITE);
                let meilleur = match d.career.quiz_score(&l.code) {
                    Some(s) => format!("Meilleur score : {s} %"),
                    None => "Jamais passé".into(),
                };
                text(col, &meilleur, f.r(14.0), MUTED);
            });
            espace(r);
            let label = if d.career.quiz_score(&l.code).is_some() { "Repasser le quiz" } else { "Passer le quiz" };
            bouton(r, f, label, act(Act::OuvrirQuiz(i)), true);
        });
    });

    c.spawn(Node { column_gap: Val::Px(12.0), ..default() }).with_children(|r| {
        if i > 0 {
            bouton(r, f, "Leçon précédente", act(Act::OuvrirLecon(i - 1)), false);
        }
        espace(r);
        if i + 1 < lessons.len() {
            if parcours(&d.career, &lessons).ouverte(i + 1) {
                bouton(r, f, "Leçon suivante", act(Act::OuvrirLecon(i + 1)), false);
            } else {
                text(r, "Réussis le quiz pour débloquer la leçon suivante", f.r(15.0), MUTED);
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Quiz.
// ---------------------------------------------------------------------------
fn page_quiz(c: &mut ChildBuilder, f: &Fonts, d: &Donnees, i: usize, quiz: Option<&QuizEnCours>) {
    let lessons = pages::formation_lessons(&d.backend);
    let Some(l) = lessons.get(i) else { return };
    let questions = pages::quiz_for(&l.code);
    let Some(quiz) = quiz else { return };
    let n = questions.len();

    retour(c, f, &l.title, act(Act::OuvrirLecon(i)));
    entete(c, f, None, &format!("Quiz — {}", l.title), &format!("{n} question{} · réussite à partir de 70 %", if n > 1 { "s" } else { "" }));

    if let Some(score) = quiz.score {
        let (fg, bg) = if score >= 70 { (GREEN, GREEN_BG) } else { (RED, RED_BG) };
        c.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(24.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor(fg),
            BorderRadius::all(Val::Px(18.0)),
        ))
        .with_children(|r| {
            text(r, &format!("{score} %"), f.b(46.0), fg);
            let msg = if score >= 70 { "Réussi — leçon validée".to_string() } else { "Échoué — seuil de réussite 70 %".to_string() };
            text(r, &msg, f.b(16.0), SOFT);
            if score >= 70 {
                let pc = parcours(&d.career, &lessons);
                match pc.suivante {
                    Some(s) => bouton(r, f, &format!("Leçon suivante : {}  →", lessons[s].title), act(Act::OuvrirLecon(s)), true),
                    None => text(r, "Programme terminé : toute la théorie est validée !", f.b(16.0), GREEN),
                }
            }
        });
    }

    for (qi, q) in questions.iter().enumerate() {
        c.spawn(card(UiRect::all(Val::Px(20.0)))).with_children(|k| {
            k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(12.0), ..default() }).with_children(|col| {
                ligne(col, |r| {
                    text(r, &format!("Q{}", qi + 1), f.m(14.0), FAINT);
                    text(r, &q.prompt, f.b(17.0), WHITE);
                });
                for (ci, choix) in q.choices.iter().enumerate() {
                    let choisi = quiz.reponses.get(qi).copied().flatten() == Some(ci);
                    let (bord, fond, action) = match quiz.score {
                        Some(_) if ci == q.correct => (GREEN, GREEN_BG, DashAction::Nothing),
                        Some(_) if choisi => (RED, RED_BG, DashAction::Nothing),
                        Some(_) => (LINE, INPUT, DashAction::Nothing),
                        None if choisi => (GOLD, ACTIVE_BG, act(Act::Repondre(qi, ci))),
                        None => (LINE, INPUT, act(Act::Repondre(qi, ci))),
                    };
                    col.spawn((
                        Button,
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(12.0),
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(fond),
                        BorderColor(bord),
                        BorderRadius::all(Val::Px(10.0)),
                        Hover { base: fond, hover: if quiz.score.is_none() { HOVER_BG } else { fond } },
                        action,
                    ))
                    .with_children(|b| {
                        // Bouton radio.
                        b.spawn((
                            Node {
                                width: Val::Px(16.0),
                                height: Val::Px(16.0),
                                border: UiRect::all(Val::Px(2.0)),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                flex_shrink: 0.0,
                                ..default()
                            },
                            BorderColor(if choisi { GOLD } else { FAINT }),
                            BorderRadius::MAX,
                        ))
                        .with_children(|o| {
                            if choisi {
                                pill_dot(o, 6.0, GOLD);
                            }
                        });
                        text(b, choix, f.r(16.0), SOFT);
                    });
                }
            });
        });
    }

    let repondues = quiz.reponses.iter().filter(|r| r.is_some()).count();
    c.spawn(Node { column_gap: Val::Px(12.0), align_items: AlignItems::Center, ..default() }).with_children(|r| {
        if quiz.score.is_some() {
            bouton(r, f, "Recommencer", act(Act::RecommencerQuiz), false);
            bouton(r, f, "Retour à la leçon", act(Act::OuvrirLecon(i)), true);
        } else if repondues == n {
            bouton(r, f, &format!("Valider ({repondues}/{n})"), act(Act::ValiderQuiz), true);
        } else {
            bouton(r, f, &format!("Valider ({repondues}/{n})"), DashAction::Nothing, false);
            text(r, "Réponds à toutes les questions pour valider.", f.r(14.0), FAINT);
        }
        espace(r);
        if let Some(s) = d.career.quiz_score(&l.code) {
            text(r, &format!("Meilleur score enregistré : {s} %"), f.r(14.0), MUTED);
        }
    });
}

// ---------------------------------------------------------------------------
// Vols encadrés (Évaluations) + briefing.
// ---------------------------------------------------------------------------
fn page_missions(c: &mut ChildBuilder, f: &Fonts, art: &DashArt, d: &Donnees) {
    let liste = missions();
    entete(c, f, Some((art, "icon_route")),
        "Vols encadrés",
        "Le programme en vol, avec l'instructeur : chaque vol met en pratique les cours qui le précèdent. \
         Les exercices s'enchaînent en vol, notés à l'atterrissage ; valide un vol (70 / 100) pour ouvrir le suivant.",
    );
    bandeau_message(c, f, d);
    let lessons = pages::formation_lessons(&d.backend);
    let faites = liste.iter().filter(|m| d.career.has_completed(&m.id)).count();
    c.spawn(card(UiRect::all(Val::Px(20.0)))).with_children(|k| {
        k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(10.0), ..default() }).with_children(|col| {
            ligne(col, |r| {
                text(r, "Missions validées", f.b(16.0), WHITE);
                espace(r);
                text(r, &format!("{faites} / {}", liste.len()), f.m(14.0), MUTED);
            });
            barre(col, 100.0 * faites as f32 / liste.len().max(1) as f32);
        });
    });
    c.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(22.0), row_gap: Val::Px(22.0), align_items: AlignItems::Stretch, ..default() })
        .with_children(|g| {
            for (i, m) in liste.iter().enumerate() {
                let ok = d.career.has_completed(&m.id);
                let verrou = verrou_mission(&d.career, i, &|c| titre_lecon(&lessons, c));
                g.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: Val::Px(0.0),
                        min_width: Val::Px(420.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0),
                        padding: UiRect::all(Val::Px(22.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(PANEL),
                    BorderColor(if ok { GREEN } else if verrou.is_none() { GOLD } else { LINE }),
                    BorderRadius::all(Val::Px(16.0)),
                ))
                .with_children(|k| {
                    ligne(k, |r| {
                        badge(r, f, &code_mission(i));
                        text(r, &format!("{} · {}", m.phase, m.aircraft_label), f.r(14.0), MUTED);
                        espace(r);
                        if ok {
                            etat(r, f, "Validée", Ton::Ok);
                        } else if verrou.is_none() {
                            etat(r, f, "Prochain vol", Ton::Attention);
                        } else {
                            etat(r, f, "Verrouillée", Ton::Neutre);
                        }
                    });
                    text(k, &m.title, f.b(21.0), if verrou.is_some() && !ok { MUTED } else { WHITE });
                    text(k, &court(&m.brief, 170), f.r(15.0), SOFT);
                    ligne(k, |r| {
                        puce(r, f, &format!("{} exercices", m.objectives.len()));
                        puce(r, f, &format!("Cours : {}", m.theory));
                        text(r, &format!("{} XP · {} cr", m.reward_xp, m.reward_credits), f.b(15.0), GOLD);
                    });
                    if let (Some(v), false) = (&verrou, ok) {
                        text(k, v, f.r(14.0), FAINT);
                    }
                    espace(k);
                    ligne(k, |r| {
                        bouton(r, f, "Briefing", act(Act::OuvrirMission(i)), false);
                        bouton(r, f, if verrou.is_some() && !ok { "Verrouillée" } else { "Démarrer" }, act(Act::DemarrerMission(i)), verrou.is_none() || ok);
                    });
                });
            }
        });
}

fn detail_objectif(k: &ObjKind) -> String {
    match *k {
        ObjKind::Takeoff => "Quitter le sol et poursuivre la montée".into(),
        ObjKind::Altitude(a) => format!("Atteindre {a:.0} ft à l'altimètre"),
        ObjKind::Heading(h, t) => format!("Prendre le cap {h:.0}° (± {t:.0}°) en vol"),
        ObjKind::Palier { alt, tol, s } => {
            format!("Altitude {alt:.0} ft à ± {tol:.0} ft, vario sous 300 ft/min, {s:.0} s d'affilée")
        }
        ObjKind::Montee { kt, tol, s } => format!("{kt:.0} kt à ± {tol:.0} kt en montant à plus de 300 ft/min, {s:.0} s d'affilée"),
        ObjKind::Descente { kt, tol, s } => {
            format!("{kt:.0} kt à ± {tol:.0} kt, descente entre 300 et 1 000 ft/min, {s:.0} s d'affilée")
        }
        ObjKind::Virage { incl, tol, tour } => format!("Inclinaison {incl:.0}° (± {tol:.0}°) jusqu'à avoir tourné de {tour:.0}°"),
        ObjKind::VolLent { kt, tol, s } => format!("{kt:.0} kt à ± {tol:.0} kt sans perdre ni prendre plus de 150 ft, {s:.0} s"),
        ObjKind::Decrochage { perte } => {
            format!("Gaz réduits, tirer jusqu'au décrochage, puis récupérer en perdant moins de {perte:.0} ft")
        }
        ObjKind::RemiseDeGaz { h } => format!("En finale, descendre sous {h:.0} ft sol puis remonter de 300 ft sans toucher"),
        ObjKind::Plane { kt, tol, s } => format!("Moteur coupé : tenir {kt:.0} kt (± {tol:.0} kt) pendant {s:.0} s"),
        ObjKind::Survol { r, .. } => format!("Passer à moins de {r:.0} m du repère"),
        ObjKind::Ils { s } => format!("Axe à ± 1° et plan de 3° à ± 0,6°, pendant {s:.0} s d'affilée"),
        ObjKind::Land(s) => format!("Toucher des roues avec un taux de chute inférieur à {s:.0} ft/min"),
        ObjKind::MoteurEnMarche => "Master, pompe, mixture plein riche, magnétos BOTH, puis démarreur (touches 5, 8, 4, 2)".into(),
        ObjKind::Radio(_) => "À la radio : Tab pour parler, F2 pour passer du Sol (121.9) à la Tour (118.7)".into(),
        ObjKind::PointArret => "Rouler au sol jusqu'au bord de la piste 05, puis s'arrêter avant de s'aligner".into(),
        ObjKind::Eloignement(m) => format!("Voler à plus de {:.0} km du terrain", m / 1000.0),
    }
}

fn page_briefing(c: &mut ChildBuilder, f: &Fonts, art: &DashArt, d: &Donnees, i: usize) {
    let liste = missions();
    let Some(m) = liste.get(i) else { return };
    let ok = d.career.has_completed(&m.id);
    retour(c, f, "Vols encadrés", act(Act::RetourMissions));
    couverture(c, |k| {
        ligne(k, |r| {
            badge(r, f, &code_mission(i));
            text(r, &format!("Phase {} · {} · vol encadré", m.phase, m.aircraft_label), f.r(15.0), MUTED);
            let lessons = pages::formation_lessons(&d.backend);
            if ok {
                etat(r, f, "Validée", Ton::Ok);
            } else if verrou_mission(&d.career, i, &|c| titre_lecon(&lessons, c)).is_some() {
                etat(r, f, "Verrouillée", Ton::Neutre);
            } else {
                etat(r, f, "Prochain vol", Ton::Attention);
            }
        });
        text(k, &m.title, f.b(32.0), WHITE);
        text(k, &m.brief, f.r(17.0), MUTED);
        ligne(k, |r| {
            puce(r, f, &format!("{} exercices", m.objectives.len()));
            puce(r, f, "Note de réussite : 70 / 100");
            puce(r, f, &format!("Récompense : {} XP · {} crédits", m.reward_xp, m.reward_credits));
        });
    });

    c.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|col| {
        section_header(col, f, "OBJECTIFS", None);
        col.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(10.0), ..default() }).with_children(|liste| {
            for (n, o) in m.objectives.iter().enumerate() {
                liste
                    .spawn((
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(14.0),
                            padding: UiRect::all(Val::Px(14.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(PANEL),
                        BorderColor(LINE),
                        BorderRadius::all(Val::Px(14.0)),
                    ))
                    .with_children(|r| {
                        r.spawn((
                            Node {
                                width: Val::Px(40.0),
                                height: Val::Px(40.0),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                flex_shrink: 0.0,
                                ..default()
                            },
                            BackgroundColor(ACTIVE_BG),
                            BorderRadius::all(Val::Px(10.0)),
                        ))
                        .with_children(|b| text(b, &format!("{:02}", n + 1), f.m(15.0), GOLD));
                        r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() }).with_children(|t| {
                            text(t, &o.label, f.b(16.0), WHITE);
                            text(t, &detail_objectif(&o.kind), f.r(14.0), MUTED);
                        });
                    });
            }
        });
    });

    let lessons = pages::formation_lessons(&d.backend);
    section(c, f, "PRÉPARATION — COURS À VALIDER AVANT LE VOL", |k| {
        k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(12.0), ..default() }).with_children(|col| {
            for code in &m.cours {
                let ci = lessons.iter().position(|l| &l.code == code);
                ligne(col, |r| {
                    dashboard::icon(r, art.img("icon_book"), 22.0, GOLD);
                    r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() }).with_children(|t| {
                        text(t, &titre_lecon(&lessons, code), f.b(16.0), WHITE);
                        let (s, _) = etat_lecon(&d.career, code);
                        text(t, &format!("État : {s}"), f.r(14.0), MUTED);
                    });
                    espace(r);
                    if let Some(ci) = ci {
                        bouton(r, f, "Ouvrir le cours", DashAction::Lesson(ci, false), false);
                    }
                });
            }
        });
    });

    let verrou = verrou_mission(&d.career, i, &|c| titre_lecon(&lessons, c));
    bandeau_message(c, f, d);
    if let (Some(v), None) = (&verrou, &d.ecrans_etat.message) {
        text(c, v, f.r(15.0), FAINT);
    }
    c.spawn(Node { column_gap: Val::Px(12.0), ..default() }).with_children(|r| {
        bouton(r, f, if verrou.is_some() { "Vol verrouillé" } else { "Démarrer la mission" }, act(Act::DemarrerMission(i)), verrou.is_none());
        bouton(r, f, "Planifier", act(Act::PlanifierMission(i)), false);
    });
}

// ---------------------------------------------------------------------------
// Débriefing (résultat de mission).
// ---------------------------------------------------------------------------
fn page_debrief(c: &mut ChildBuilder, f: &Fonts, d: &Donnees) {
    retour(c, f, "Tableau de bord", DashAction::Go(AppState::MainMenu));
    let am = &d.am;
    let Some(idx) = am.idx else {
        entete(c, f, None, "Débriefing", "Aucun vol à débriefer pour l'instant.");
        return;
    };
    let Some(m) = missions().get(idx).cloned() else { return };
    entete(c, f, None, &format!("Débriefing — {}", m.title), &format!("{} · {}", code_mission(idx), m.aircraft_label));

    let reussi = am.note >= 70;
    let (fg, bg) = if reussi { (GREEN, GREEN_BG) } else { (RED, RED_BG) };
    c.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(6.0),
            padding: UiRect::all(Val::Px(26.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(bg),
        BorderColor(fg),
        BorderRadius::all(Val::Px(18.0)),
    ))
    .with_children(|r| {
        text(r, &format!("{}  ·  {} / 100", am.lettre, am.note), f.b(46.0), fg);
        text(r, &am.mention, f.b(18.0), SOFT);
    });

    section(c, f, "OBJECTIFS", |k| {
        for (i, o) in m.objectives.iter().enumerate() {
            let ok = am.done.get(i).copied().unwrap_or(false);
            ligne(k, |r| {
                pill_dot(r, 10.0, if ok { GREEN } else { RED });
                text(r, &o.label, f.r(16.0), SOFT);
                espace(r);
                text(r, if ok { "Atteint" } else { "Manqué" }, f.b(14.0), if ok { GREEN } else { RED });
            });
        }
    });

    let qualite = match am.sink_fpm {
        s if s < 150.0 => "en douceur",
        s if s < 300.0 => "correct",
        s if s < 500.0 => "ferme",
        _ => "brutal",
    };
    section(c, f, "ATTERRISSAGE", |k| {
        text(k, &format!("Taux de chute au toucher : {:.0} ft/min ({qualite})", am.sink_fpm), f.r(16.0), SOFT);
        if am.stalled_ever {
            text(k, "Décrochage détecté en vol : −10 points.", f.b(15.0), RED);
        }
    });

    if !am.points_forts.is_empty() {
        section(c, f, "POINTS FORTS", |k| {
            for p in &am.points_forts {
                ligne(k, |r| {
                    pill_dot(r, 10.0, GREEN);
                    text(r, &(p[..1].to_uppercase() + &p[1..]), f.r(16.0), SOFT);
                });
            }
        });
    }

    section(c, f, "OBSERVATIONS DE L'INSTRUCTEUR", |k| {
        if am.observations.is_empty() {
            text(k, "Aucune correction en vol : pilotage propre.", f.r(16.0), GREEN);
        } else {
            for (o, n) in &am.observations {
                ligne(k, |r| {
                    pill_dot(r, 10.0, RED);
                    text(r, &format!("{}{}", o[..1].to_uppercase() + &o[1..], if *n > 1 { format!(" (×{n})") } else { String::new() }), f.r(16.0), SOFT);
                });
            }
            text(k, &format!("Corrections de l'instructeur : −{} points.", am.penalite_instructeur), f.b(15.0), RED);
        }
    });

    // Le mot de l'instructeur : ce qui va, une chose à travailler, un encouragement.
    let prenom = if d.session.is_authed() { d.session.username().split_whitespace().next().unwrap_or("").to_string() } else { String::new() };
    let mot = crate::instructeur::mot_instructeur(&prenom, am.note, am.sink_fpm, &am.points_forts, &am.observations);
    section(c, f, "LE MOT DE TON INSTRUCTEUR", |k| {
        text(k, &format!("« {mot} »"), f.r(16.0), WHITE);
    });

    section(c, f, "RÉCOMPENSES", |k| {
        ligne(k, |r| {
            for (v, l, col) in [
                (format!("+{} XP", am.gained_xp), "expérience", GOLD),
                (format!("+{} cr", am.gained_credits), "crédits", GOLD),
                (format!("Niveau {}", d.career.level()), d.career.licence(), WHITE),
            ] {
                r.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: Val::Px(0.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(4.0),
                        padding: UiRect::all(Val::Px(16.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(INPUT),
                    BorderColor(LINE),
                    BorderRadius::all(Val::Px(12.0)),
                ))
                .with_children(|t| {
                    text(t, &v, f.b(24.0), col);
                    text(t, l, f.r(14.0), MUTED);
                });
            }
        });
        if am.first_time {
            ligne(k, |r| etat(r, f, "Première réussite de cette mission", Ton::Ok));
        }
    });

    c.spawn(Node { column_gap: Val::Px(12.0), ..default() }).with_children(|r| {
        bouton(r, f, "Refaire la mission", act(Act::DemarrerMission(idx)), false);
        bouton(r, f, "Retour au tableau de bord", DashAction::Go(AppState::MainMenu), true);
    });
}

// ---------------------------------------------------------------------------
// Planifier un vol (Calendrier).
// ---------------------------------------------------------------------------
fn page_planifier(c: &mut ChildBuilder, f: &Fonts, art: &DashArt, d: &Donnees, plan: Plan) {
    entete(c, f, Some((art, "icon_calendar")), "Calendrier des vols", "Planifie tes vols encadrés et tes vols libres, puis lance-les le moment venu.");

    let acts = activites(&d.backend);
    let (avions, _, _) = pages::catalog_lists(&d.backend);
    let a = acts.get(plan.activite.min(acts.len().saturating_sub(1))).cloned();
    let mission = a.as_ref().and_then(|(_, id)| id.clone()).and_then(|id| missions().into_iter().find(|m| m.id == id));
    let avion = match &mission {
        Some(m) => format!("{} (imposé par la mission)", m.aircraft_label),
        None => avions.get(plan.avion).map(|(l, c)| format!("{l} ({c})")).unwrap_or_default(),
    };
    let jour = today_epoch_day() + plan.jour;
    let jour_txt = match plan.jour {
        0 | 1 => format!("{} · {}", relative_day(jour), format_day(jour)),
        _ => format_day(jour),
    };

    section(c, f, "NOUVEAU VOL", |k| {
        let champ = |k: &mut ChildBuilder, label: &str, valeur: &str, moins: Option<Act>, plus: Option<Act>| {
            ligne(k, |r| {
                r.spawn(Node { width: Val::Px(150.0), flex_shrink: 0.0, ..default() }).with_children(|t| text(t, label, f.b(13.0), FAINT));
                if let Some(m) = moins {
                    bouton(r, f, "‹", act(m), false);
                }
                r.spawn(Node { min_width: Val::Px(360.0), justify_content: JustifyContent::Center, ..default() })
                    .with_children(|t| text(t, valeur, f.b(17.0), WHITE));
                if let Some(p) = plus {
                    bouton(r, f, "›", act(p), false);
                }
            });
        };
        champ(k, "ACTIVITÉ", &a.as_ref().map(|x| x.0.clone()).unwrap_or_default(), Some(Act::PlanActivite(-1)), Some(Act::PlanActivite(1)));
        if mission.is_some() {
            champ(k, "AVION", &avion, None, None);
        } else {
            champ(k, "AVION", &avion, Some(Act::PlanAvion(-1)), Some(Act::PlanAvion(1)));
        }
        champ(k, "JOUR", &jour_txt, Some(Act::PlanJour(-1)), Some(Act::PlanJour(1)));
        champ(k, "HEURE", &format!("{:02}:00", plan.heure), Some(Act::PlanHeure(-1)), Some(Act::PlanHeure(1)));
        let vol = vol_du_plan(&plan, mission.is_some());
        let (nom, _) = crate::plan_vol::ITINERAIRES[vol.itineraire.min(crate::plan_vol::ITINERAIRES.len() - 1)];
        if mission.is_some() {
            champ(k, "ITINÉRAIRE", &format!("{nom} (imposé par la mission)"), None, None);
        } else {
            champ(k, "ITINÉRAIRE", nom, Some(Act::PlanItineraire(-1)), Some(Act::PlanItineraire(1)));
        }
        champ(k, "ALTITUDE", &format!("{:.0} ft", vol.altitude_ft), Some(Act::PlanAltitude(-1)), Some(Act::PlanAltitude(1)));
        champ(k, "CARBURANT", &format!("{:.0} L", vol.carburant_l), Some(Act::PlanCarburant(-1)), Some(Act::PlanCarburant(1)));
        let pax = match vol.passagers {
            0 => "Aucun".to_string(),
            1 => "1 passager".to_string(),
            n => format!("{n} passagers"),
        };
        champ(k, "PASSAGERS", &pax, Some(Act::PlanPassagers(-1)), Some(Act::PlanPassagers(1)));
        let desc = match &mission {
            Some(m) => format!("Mission encadrée — {}", court(&m.brief, 140)),
            None => "Vol libre : aucun objectif imposé ; le vol compte dans ton carnet et ta récence.".into(),
        };
        text(k, &desc, f.r(14.0), MUTED);
    });

    let vol = vol_du_plan(&plan, mission.is_some());
    section(c, f, "CARTES", |k| {
        let o = d.ecrans_etat.onglet;
        ligne(k, |r| {
            bouton(r, f, "Carte de navigation", act(Act::OngletCarte(0)), o == 0);
            bouton(r, f, "VAC Maya-Maya", act(Act::OngletCarte(1)), o == 1);
            bouton(r, f, "Approche ILS 05", act(Act::OngletCarte(3)), o == 3);
            bouton(r, f, "Atlas Afrique centrale", act(Act::OngletCarte(2)), o == 2);
            if o == 0 && mission.is_none() {
                espace(r);
                bouton(r, f, "Retirer le dernier point", act(Act::RetirerPoint), false);
                bouton(r, f, "Effacer la route", act(Act::EffacerRoute), false);
            }
        });
        match o {
            1 => carte_vac(k, f, &d.cartes),
            3 => {
                text(k, "Carte d'approche aux instruments ILS Z RWY 05 — procédure du jeu, construite sur l'ILS simulé (localizer, plan à 3°, NDB, VOR-DME).", f.r(14.0), MUTED);
                carte_image(k, f, d.cartes.ils.clone(), (crate::ils::W, crate::ils::H), crate::ils::etiquettes(), 0, 900.0);
            }
            2 => atlas_ui(k, f, &d.cartes, d.ecrans_etat.atlas_pays, d.ecrans_etat.atlas_ad.as_deref()),
            _ => carte_navigation(k, f, &d.cartes, mission.is_none()),
        }
    });
    if o_nav(&d) {
        journal_navigation(c, f, &avion_du_plan(&d.backend, &plan).0, &vol);
    }

    // Vérifications du plan de vol : le vol ne peut être planifié que si aucune ne bloque.
    let (calc, verifs) = verifier_plan(&d.backend, &plan);
    section(c, f, "VÉRIFICATIONS DU PLAN DE VOL", |k| {
        text(
            k,
            &format!(
                "Distance {:.0} NM · durée ≈ {} min à {:.0} kt · carburant nécessaire {:.0} L (réserve 30 min comprise)",
                calc.distance_nm,
                (calc.duree_h * 60.0).round(),
                crate::plan_vol::CROISIERE_KT,
                calc.carburant_necessaire_l
            ),
            f.r(14.0),
            MUTED,
        );
        for v in &verifs {
            let col = match v.niveau {
                crate::plan_vol::Niveau::Ok => GREEN,
                crate::plan_vol::Niveau::Attention => GOLD,
                crate::plan_vol::Niveau::Bloquant => RED,
            };
            ligne(k, |r| {
                pill_dot(r, 10.0, col);
                text(r, &v.texte, f.r(15.0), SOFT);
            });
        }
        if crate::plan_vol::valide(&verifs) {
            ligne(k, |r| bouton(r, f, "Planifier ce vol", act(Act::Planifier), true));
        } else {
            text(k, "Corrige les points en rouge pour pouvoir déposer ce plan de vol.", f.b(15.0), RED);
        }
    });

    let n = d.career.upcoming().len();
    c.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|col| {
        section_header(col, f, &format!("À VENIR ({n})"), None);
        // Rempli et tenu à jour par le tableau de bord (Lancer / Annuler).
        col.spawn((card(UiRect::all(Val::Px(10.0))), UpcomingList));
    });

    section(c, f, "DÉJÀ VOLÉ", |k| {
        text(
            k,
            &format!(
                "{} vol{} · {} h de vol · {} atterrissage{} ces 90 derniers jours",
                d.career.flights,
                if d.career.flights > 1 { "s" } else { "" },
                pages::decimal(d.career.flight_minutes / 60.0, 1),
                d.career.recent_landings(),
                if d.career.recent_landings() > 1 { "s" } else { "" },
            ),
            f.r(16.0),
            SOFT,
        );
        ligne(k, |r| bouton(r, f, "Ouvrir le carnet de vol", DashAction::Go(AppState::Carnet), false));
    });
}

// ---------------------------------------------------------------------------
// Carnet de vol (Profil).
// ---------------------------------------------------------------------------
fn page_carnet(c: &mut ChildBuilder, f: &Fonts, art: &DashArt, d: &Donnees) {
    let authed = d.session.is_authed();
    let nom = if authed { d.session.username() } else { "Invité".into() };
    c.spawn(card(UiRect::all(Val::Px(26.0)))).with_children(|k| {
        k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(20.0), ..default() }).with_children(|col| {
            ligne(col, |r| {
                image(r, art.img("avatar"), 88.0, 88.0);
                r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() }).with_children(|t| {
                    text(t, &nom, f.b(28.0), WHITE);
                    text(t, if authed { "Carnet synchronisé avec l'académie" } else { "Carnet local (mode invité)" }, f.m(14.0), MUTED);
                    ligne(t, |b| {
                        etat(b, f, "Base FCBB · Maya-Maya", Ton::Info);
                        etat(b, f, d.career.licence(), Ton::Attention);
                    });
                });
            });
            ligne(col, |r| {
                text(r, &format!("niveau {}", d.career.level()), f.m(14.0), MUTED);
                espace(r);
                text(r, &format!("{}%", d.career.level_pct()), f.m(14.0), MUTED);
            });
            barre(col, d.career.level_pct() as f32);

            // Statistiques : serveur si disponible, sinon carnet local.
            let (vols, heures, poser) = match d.session.carnet() {
                net::CarnetState::Ready(c) if authed => (
                    c.stats.flights.to_string(),
                    format!("{} h", pages::decimal(c.stats.total_hours, 1)),
                    c.stats.best_landing_fpm.map(|v| format!("{v:.0} ft/min")).unwrap_or_else(|| "—".into()),
                ),
                _ => (d.career.flights.to_string(), format!("{} h", pages::decimal(d.career.flight_minutes / 60.0, 1)), "—".into()),
            };
            ligne(col, |r| {
                for (v, l) in [(vols, "Vols"), (heures, "Heures de vol"), (poser, "Meilleur poser")] {
                    r.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_basis: Val::Px(0.0),
                            min_width: Val::Px(180.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(4.0),
                            padding: UiRect::all(Val::Px(16.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(INPUT),
                        BorderColor(LINE),
                        BorderRadius::all(Val::Px(12.0)),
                    ))
                    .with_children(|t| {
                        text(t, &v, f.b(26.0), WHITE);
                        text(t, l, f.r(14.0), MUTED);
                    });
                }
            });
        });
    });

    c.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|col| {
        col.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, margin: UiRect::bottom(Val::Px(12.0)), ..default() })
            .with_children(|r| {
                text(r, "DERNIERS VOLS", f.b(15.0), SOFT);
                if authed {
                    bouton(r, f, "Actualiser", act(Act::ActualiserCarnet), false);
                }
            });
        col.spawn(card(UiRect::all(Val::Px(16.0)))).with_children(|k| {
            k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), ..default() }).with_children(|liste| {
                if !authed {
                    text(
                        liste,
                        "Tu joues en invité : seuls tes vols locaux sont comptés. Connecte-toi (Paramètres → Compte) pour tenir ton carnet de vol complet.",
                        f.r(16.0),
                        SOFT,
                    );
                    return;
                }
                match d.session.carnet() {
                    net::CarnetState::Idle | net::CarnetState::Loading => text(liste, "Chargement du carnet…", f.r(16.0), MUTED),
                    net::CarnetState::Error => text(liste, "Serveur injoignable. Réessaie avec « Actualiser ».", f.r(16.0), RED),
                    net::CarnetState::Ready(data) => {
                        if data.flights.is_empty() {
                            text(liste, "Aucun vol pour l'instant — va voler !", f.r(16.0), MUTED);
                        }
                        for fl in data.flights.iter().take(12) {
                            liste
                                .spawn((
                                    Node { align_items: AlignItems::Center, column_gap: Val::Px(14.0), padding: UiRect::axes(Val::Px(12.0), Val::Px(10.0)), ..default() },
                                    BackgroundColor(INPUT),
                                    BorderRadius::all(Val::Px(10.0)),
                                ))
                                .with_children(|r| {
                                    text(r, &fl.at.chars().take(10).collect::<String>(), f.m(14.0), FAINT);
                                    badge(r, f, &fl.aircraft_code);
                                    text(r, fl.scenario_code.as_deref().unwrap_or("Vol libre"), f.r(15.0), SOFT);
                                    espace(r);
                                    text(r, &format!("{} min", pages::decimal(fl.duration_minutes, 1)), f.m(14.0), MUTED);
                                    let poser = fl.landing_sink_fpm.map(|v| format!("poser {v:.0} ft/min")).unwrap_or_else(|| "poser —".into());
                                    text(r, &poser, f.m(14.0), MUTED);
                                });
                        }
                    }
                }
            });
        });
    });
}

// ---------------------------------------------------------------------------
// Paramètres.
// ---------------------------------------------------------------------------
fn page_parametres(c: &mut ChildBuilder, f: &Fonts, d: &Donnees) {
    entete(c, f, None, "Paramètres", "Son, graphismes, compte, commandes, mentions et crédits.");
    let reglage = |c: &mut ChildBuilder, titre: &str, desc: &str, bouton_label: &str, action: Act| {
        c.spawn(card(UiRect::all(Val::Px(20.0)))).with_children(|k| {
            ligne(k, |r| {
                r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), flex_shrink: 1.0, ..default() }).with_children(|t| {
                    text(t, titre, f.b(17.0), WHITE);
                    text(t, desc, f.r(14.0), MUTED);
                });
                espace(r);
                bouton(r, f, bouton_label, act(action), false);
            });
        });
    };
    reglage(c, "Son", "Bruit du moteur pendant le vol.", if d.opts.sound_on { "Activé" } else { "Coupé" }, Act::BasculerSon);
    reglage(
        c,
        "Météo",
        "Réelle : le bulletin officiel de Maya-Maya (METAR, en ligne), mis à jour toutes les 15 min. Simulée : selon l'heure. F4 en vol choisit une situation.",
        if d.opts.meteo_reelle { "Réelle" } else { "Simulée" },
        Act::BasculerMeteoReelle,
    );
    let choisie = crate::region::region_choisie();
    let nom_choisie = crate::region::regions_pretes().into_iter().find(|(id, _)| *id == choisie).map_or(choisie.clone(), |(_, n)| n);
    reglage(
        c,
        "Région de départ",
        "Ville et aéroport où commencent tes vols (Brazzaville Maya-Maya, Pointe-Noire Agostinho-Neto…). Le changement s'applique au prochain lancement du jeu.",
        &nom_choisie,
        Act::ChangerRegionDepart,
    );
    reglage(
        c,
        "Pilote",
        "Ton personnage, pendant la visite prévol autour de l'avion.",
        if d.career.pilote_femme { "Femme" } else { "Homme" },
        Act::BasculerPilote,
    );
    reglage(
        c,
        "Graphismes",
        "Bas : sans ombres · Moyen : ombres · Haut : ombres, occlusion, halo des feux · Ultra (carte dédiée) : anticrénelage temporel, ombres 4K sur 3 km, détail plus loin. F3 en vol : images par seconde.",
        d.gfx.preset.label(),
        Act::ChangerGraphismes,
    );
    let (compte, label) = if d.session.is_authed() {
        (format!("Connecté : {}", d.session.username()), "Se déconnecter")
    } else {
        ("Mode invité : progression locale uniquement.".to_string(), "Se connecter")
    };
    reglage(c, "Compte", &compte, label, Act::Compte);

    // Commandes : cliquer sur une touche ou un bouton, puis appuyer sur le nouveau.
    let attente = d.ecrans_etat.remap;
    section(c, f, "COMMANDES — CLAVIER ET MANETTE", |k| {
        text(k, "Clique sur une touche ou un bouton pour le changer, puis appuie sur le nouveau (Échap : annuler). Une touche déjà prise est retirée de l'autre commande.", f.r(14.0), MUTED);
        if let Some(m) = &d.ecrans_etat.message {
            text(k, m, f.b(14.0), GOLD);
        }
        for (i, (_, nom, touche, bouton_pad)) in crate::input::commandes_actuelles().into_iter().enumerate() {
            ligne(k, |r| {
                r.spawn(Node { width: Val::Px(260.0), ..default() }).with_children(|t| text(t, &nom, f.r(15.0), SOFT));
                let lib = |v: &str, attend: bool| if attend { "Appuie…".to_string() } else if v.is_empty() { "—".to_string() } else { v.to_string() };
                bouton(r, f, &lib(&touche, attente == Some((i, false))), act(Act::Remapper(i, false)), attente == Some((i, false)));
                bouton(r, f, &lib(&bouton_pad, attente == Some((i, true))), act(Act::Remapper(i, true)), attente == Some((i, true)));
            });
        }
        ligne(k, |r| bouton(r, f, "Tout remettre par défaut", act(Act::CommandesParDefaut), false));
        text(k, pages::CONTROLS_HELP, f.r(14.0), MUTED);
    });
    section(c, f, "À SAVOIR", |k| text(k, crate::fleet::AVERTISSEMENT, f.r(14.0), SOFT));
    let credits = crate::fleet::credits();
    section(c, f, "CRÉDITS ET LICENCES", |k| {
        for cr in &credits {
            text(k, cr, f.r(14.0), MUTED);
        }
    });
}

// ---------------------------------------------------------------------------
// Espace instructeur.
// ---------------------------------------------------------------------------
fn page_instructeur(c: &mut ChildBuilder, f: &Fonts, art: &DashArt, d: &Donnees) {
    entete(c, f, Some((art, "icon_users")),
        "Espace instructeur",
        "Prépare des exercices sans toucher au code : situations de vol (F10 en vol pour en enregistrer une) et vols encadrés en fichiers.",
    );
    if let Some(m) = &d.ecrans_etat.message {
        c.spawn(card(UiRect::all(Val::Px(16.0)))).with_children(|k| text(k, m, f.r(14.0), GOLD));
    }
    section(c, f, "SITUATIONS DE VOL", |k| {
        text(k, "Une situation reprend un vol là où il a été enregistré (position, vitesse, carburant, pannes, météo, heure). Ajoute une consigne dans le fichier pour en faire un exercice : elle est lue à l'élève au départ.", f.r(14.0), MUTED);
        let liste = crate::espace_instructeur::situations();
        if liste.is_empty() {
            text(k, "Aucune situation : en vol, appuie sur F10 pour enregistrer celle du moment.", f.r(15.0), SOFT);
        }
        for (i, s) in liste.iter().enumerate().take(20) {
            ligne(k, |r| {
                r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), flex_grow: 1.0, flex_shrink: 1.0, ..default() }).with_children(|t| {
                    text(t, &s.titre, f.b(16.0), WHITE);
                    let sous = if s.consigne.is_empty() { "sans consigne".to_string() } else { s.consigne.clone() };
                    text(t, &format!("{}{sous}", if s.livree { "exercice livré · " } else { "" }), f.r(13.0), MUTED);
                });
                bouton(r, f, "Voler", act(Act::VolerSituation(i)), true);
            });
        }
        ligne(k, |r| bouton(r, f, "Ouvrir le dossier des situations", act(Act::OuvrirDossier(0)), false));
    });
    section(c, f, "VOLS ENCADRÉS (FICHIERS)", |k| {
        text(k, "« Modifier » copie la mission dans ton dossier et l'ouvre dans le Bloc-notes : ta copie remplace la mission livrée. Enregistre, puis « Recharger les missions ». Le format est décrit dans assets/missions/LISEZMOI.md.", f.r(14.0), MUTED);
        for (i, m) in crate::career::missions().iter().enumerate() {
            let perso = crate::espace_instructeur::fichier_instructeur(&m.id).is_some();
            ligne(k, |r| {
                r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), flex_grow: 1.0, flex_shrink: 1.0, ..default() }).with_children(|t| {
                    text(t, &format!("{} · {}", m.phase, m.title), f.b(16.0), WHITE);
                    text(t, &format!("{} · {} exercices{}", m.id, m.objectives.len(), if perso { " · modifiée par l'instructeur" } else { "" }), f.r(13.0), MUTED);
                });
                bouton(r, f, if perso { "Ouvrir" } else { "Modifier" }, act(Act::ModifierMission(i)), false);
            });
        }
        ligne(k, |r| {
            bouton(r, f, "Nouvelle mission", act(Act::NouvelleMission), true);
            bouton(r, f, "Recharger les missions", act(Act::RechargerMissions), false);
            bouton(r, f, "Ouvrir le dossier des missions", act(Act::OuvrirDossier(1)), false);
        });
    });
}

// ---------------------------------------------------------------------------
// Vol libre.
// ---------------------------------------------------------------------------
fn page_vol_libre(c: &mut ChildBuilder, f: &Fonts, art: &DashArt, d: &Donnees) {
    let (avions, scenarios, statut) = pages::catalog_lists(&d.backend);
    let ai = d.sel.aircraft_idx.min(avions.len().saturating_sub(1));
    let si = d.sel.scenario_idx.min(scenarios.len().saturating_sub(1));
    entete(c, f, Some((art, "icon_star")),
        "Vol libre",
        "Choisis un avion et un scénario, puis décolle. Le vol compte dans ton carnet et ta récence.",
    );

    c.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|col| {
        section_header(col, f, "AVION", None);
        col.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(18.0), row_gap: Val::Px(18.0), ..default() }).with_children(|g| {
            for (i, (nom, code)) in avions.iter().enumerate() {
                let choisi = i == ai;
                g.spawn(Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), min_width: Val::Px(260.0), flex_direction: FlexDirection::Column, ..default() })
                    .with_children(|w| {
                        carte_cliquable(w, act(Act::ChoisirAvion(i)), if choisi { GOLD } else { LINE }, |k| {
                            ligne(k, |r| {
                                badge(r, f, crate::fleet::code_affiche(code));
                                espace(r);
                                if choisi {
                                    etat(r, f, "Choisi", Ton::Attention);
                                }
                            });
                            text(k, nom, f.b(18.0), WHITE);
                            text(
                                k,
                                if crate::fleet::a_un_modele(code) { "Modèle 3D détaillé" } else { "Formes simples" },
                                f.r(14.0),
                                MUTED,
                            );
                        });
                    });
            }
        });
    });

    c.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|col| {
        section_header(col, f, "SCÉNARIO", None);
        ligne(col, |r| {
            for (i, s) in scenarios.iter().enumerate() {
                let choisi = i == si;
                let (bg, bord, coul) = if choisi { (ACTIVE_BG, GOLD, GOLD) } else { (PANEL, LINE, SOFT) };
                r.spawn((
                    Button,
                    Node { padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
                    BackgroundColor(bg),
                    BorderColor(bord),
                    BorderRadius::MAX,
                    Hover { base: bg, hover: HOVER_BG },
                    act(Act::ChoisirScenario(i)),
                ))
                .with_children(|b| text(b, s, f.b(15.0), coul));
            }
        });
    });

    c.spawn(card(UiRect::all(Val::Px(22.0)))).with_children(|k| {
        ligne(k, |r| {
            r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() }).with_children(|t| {
                let nom = avions.get(ai).map(|a| a.0.clone()).unwrap_or_default();
                text(t, &format!("{nom} · {}", scenarios.get(si).cloned().unwrap_or_default()), f.b(18.0), WHITE);
                text(t, &format!("Départ : piste de Maya-Maya (FCBB) · {statut}"), f.r(14.0), MUTED);
            });
            espace(r);
            bouton(r, f, "Décoller", act(Act::Decoller), true);
        });
    });
}

/// Outil de dev : `ACADEMIE_ACTES="quiz:1;rep:0:2;rep:1:2;valider"` rejoue des
/// actions (comme des clics) au démarrage, pour vérifier les pages par capture.
/// Jetons : lecon:i, quiz:i, rep:q:c, valider, recommencer, mission:i, demarrer:i,
/// planifier, activite:±n, jour:±n, heure:±n, itineraire:±n, altitude:±n, carburant:±n, passagers:±n, avion:i, scenario:i, son, graphismes, decoller.
fn dev_actes(mut frame: Local<u32>, mut acts: EventWriter<Act>) {
    *frame += 1;
    if *frame != 10 {
        return;
    }
    let Ok(v) = std::env::var("ACADEMIE_ACTES") else { return };
    for tok in v.split(';') {
        let p: Vec<&str> = tok.trim().split(':').collect();
        let n = |i: usize| p.get(i).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
        let a = match p[0] {
            "lecon" => Act::OuvrirLecon(n(1) as usize),
            "quiz" => Act::OuvrirQuiz(n(1) as usize),
            "rep" => Act::Repondre(n(1) as usize, n(2) as usize),
            "valider" => Act::ValiderQuiz,
            "situation" => Act::VolerSituation(n(1) as usize),
            "recharger" => Act::RechargerMissions,
            "recommencer" => Act::RecommencerQuiz,
            "mission" => Act::OuvrirMission(n(1) as usize),
            "demarrer" => Act::DemarrerMission(n(1) as usize),
            "planifier" => Act::Planifier,
            "activite" => Act::PlanActivite(n(1) as i8),
            "jour" => Act::PlanJour(n(1) as i8),
            "heure" => Act::PlanHeure(n(1) as i8),
            "itineraire" => Act::PlanItineraire(n(1) as i8),
            "vac" => Act::OngletCarte(1),
            "atlas" => Act::OngletCarte(2),
            "ils" => Act::OngletCarte(3),
            "pays" => Act::AtlasPays(n(1) as i8),
            "aerodrome" => {
                let id = p.get(1).copied().unwrap_or("");
                match crate::atlas::donnees().aerodromes.iter().position(|a| a.ident == id) {
                    Some(i) => Act::AtlasAerodrome(i),
                    None => continue,
                }
            }
            "altitude" => Act::PlanAltitude(n(1) as i8),
            "carburant" => Act::PlanCarburant(n(1) as i8),
            "passagers" => Act::PlanPassagers(n(1) as i8),
            "avion" => Act::ChoisirAvion(n(1) as usize),
            "scenario" => Act::ChoisirScenario(n(1) as usize),
            "son" => Act::BasculerSon,
            "graphismes" => Act::ChangerGraphismes,
            "decoller" => Act::Decoller,
            _ => continue,
        };
        acts.send(a);
    }
}

// ---------------------------------------------------------------------------
// Plan de vol sur la carte : carte de navigation, journal, carte VAC.
// ---------------------------------------------------------------------------
/// Largeur d'affichage des cartes (px d'interface).
const CARTE_L: f32 = 1100.0;

/// Prépare les images des cartes (première ouverture) et y redessine la route.
/// Dessine le fond du graphe des modules (une fois par nombre de modules).
fn preparer_graphe(
    state: Res<State<AppState>>,
    backend: Res<net::Backend>,
    mut graphe: ResMut<crate::graphe_modules::GrapheModules>,
    mut images: ResMut<Assets<Image>>,
    career: Res<Career>,
) {
    if *state.get() != AppState::Formation {
        return;
    }
    let lessons = pages::formation_lessons(&backend);
    let modules = modules_du_programme(&lessons);
    let n = modules.len();
    let fait = module_en_cours(&parcours(&career, &lessons), &lessons, &modules);
    if (n, fait) != (graphe.n, graphe.fait) {
        graphe.n = n;
        graphe.fait = fait;
        images.insert(&graphe.image, crate::graphe_modules::dessiner(n, fait));
    }
}

fn preparer_cartes(
    state: Res<State<AppState>>,
    ecrans: Res<Ecrans>,
    backend: Res<net::Backend>,
    mut cartes: ResMut<crate::carte_nav::Cartes>,
    mut images: ResMut<Assets<Image>>,
) {
    if *state.get() != AppState::Planner {
        return;
    }
    let mission = avion_du_plan(&backend, &ecrans.plan).1;
    let trace = vol_du_plan(&ecrans.plan, mission).trace();
    cartes.mettre_a_jour(&mut images, &trace);
    if ecrans.onglet == 2 {
        cartes.atlas(&mut images, pays_atlas(ecrans.atlas_pays));
        if let Some(id) = ecrans.atlas_ad.as_deref() {
            cartes.vac_aerodrome(&mut images, id);
        }
    }
}

/// Clic sur la carte de l'atlas : choisit l'aérodrome le plus proche.
fn clic_atlas(
    q: Query<(&Interaction, &bevy::ui::RelativeCursorPosition), (Changed<Interaction>, With<CarteAtlasClic>)>,
    cartes: Res<crate::carte_nav::Cartes>,
    mut ecrans: ResMut<Ecrans>,
) {
    for (i, pos) in &q {
        let (Some(n), Some(e)) = (pos.normalized, cartes.atlas_emprise) else { continue };
        if *i != Interaction::Pressed || !pos.mouse_over() {
            continue;
        }
        if let Some(a) = crate::atlas::aerodrome_clique(pays_atlas(ecrans.atlas_pays), &e, n) {
            ecrans.atlas_ad = Some(a.ident.clone());
            ecrans.rev += 1;
        }
    }
}

fn o_nav(d: &Donnees) -> bool {
    d.ecrans_etat.onglet == 0
}

/// Clic sur la carte de navigation : nouveau point tournant (accroché au
/// point de report le plus proche).
fn clic_carte(
    q: Query<(&Interaction, &bevy::ui::RelativeCursorPosition), (Changed<Interaction>, With<CarteClic>)>,
    backend: Res<net::Backend>,
    mut ecrans: ResMut<Ecrans>,
) {
    for (i, pos) in &q {
        let Some(n) = pos.normalized else { continue };
        if *i != Interaction::Pressed || !pos.mouse_over() || avion_du_plan(&backend, &ecrans.plan).1 {
            continue;
        }
        let p = crate::carte_nav::NAV.depuis_frac(n);
        ecrans.plan.vol.ajouter_point(p);
        ecrans.rev += 1;
    }
}

/// Image d'une carte et ses textes posés par-dessus.
fn carte_avec_textes(k: &mut ChildBuilder, f: &Fonts, img: Handle<Image>, v: &crate::carte_nav::Vue, textes: Vec<crate::carte_nav::Etiquette>, cliquable: bool, largeur: f32) {
    carte_image(k, f, img, (v.w, v.h), textes, if cliquable { 1 } else { 0 }, largeur);
}

/// Image de carte (taille `px`) avec ses textes ; `clic` : 0 rien, 1 route, 2 atlas.
fn carte_image(k: &mut ChildBuilder, f: &Fonts, img: Handle<Image>, px: (u32, u32), textes: Vec<crate::carte_nav::Etiquette>, clic: u8, largeur: f32) {
    use crate::carte_nav::Style;
    let h = largeur * px.1 as f32 / px.0 as f32;
    let mut n = k.spawn((
        Node { width: Val::Px(largeur), height: Val::Px(h), border: UiRect::all(Val::Px(2.0)), ..default() },
        BorderColor(Color::srgb(0.1, 0.1, 0.12)),
        ImageNode::new(img),
    ));
    match clic {
        1 => {
            n.insert((Interaction::default(), bevy::ui::RelativeCursorPosition::default(), CarteClic));
        }
        2 => {
            n.insert((Interaction::default(), bevy::ui::RelativeCursorPosition::default(), CarteAtlasClic));
        }
        _ => {}
    }
    n.with_children(|c| {
        for e in textes {
            let (col, taille, gras) = match e.style {
                Style::Lieu => (Color::srgb(0.10, 0.10, 0.12), 14.0, true),
                Style::Point => (Color::srgb(0.04, 0.16, 0.55), 12.0, true),
                Style::Espace => (Color::srgb(0.04, 0.16, 0.55), 12.0, true),
                Style::Interdit => (Color::srgb(0.75, 0.04, 0.04), 12.0, true),
                Style::Aerodrome => (Color::srgb(0.55, 0.03, 0.38), 12.0, true),
                Style::Balise => (Color::srgb(0.04, 0.16, 0.55), 11.0, false),
                Style::Echelle => (Color::srgb(0.02, 0.02, 0.03), 11.0, true),
                Style::PlaqueTitre => (Color::srgb(0.02, 0.02, 0.03), 17.0, true),
                Style::Plaque => (Color::srgb(0.05, 0.05, 0.06), 11.5, false),
                Style::PlaqueGras => (Color::srgb(0.02, 0.02, 0.03), 13.0, true),
                Style::PlaquePetit => (Color::srgb(0.10, 0.10, 0.12), 9.5, false),
                Style::PlaqueAlerte => (Color::srgb(0.70, 0.04, 0.04), 11.0, true),
            };
            c.spawn((
                Node { position_type: PositionType::Absolute, left: Val::Percent(e.pos.x * 100.0), top: Val::Percent(e.pos.y * 100.0), ..default() },
                Text::new(e.texte),
                if gras { f.b(taille) } else { f.r(taille) },
                TextColor(col),
            ));
        }
    });
}

fn carte_navigation(k: &mut ChildBuilder, f: &Fonts, cartes: &crate::carte_nav::Cartes, cliquable: bool) {
    let v = crate::carte_nav::NAV;
    text(
        k,
        &format!(
            "Carte de navigation — région de Brazzaville, {:.0} × {:.0} km (nord en haut, quadrillage 0,05°). {}",
            (v.e1 - v.e0) / 1000.0,
            (v.n1 - v.n0) / 1000.0,
            if cliquable { "Clique pour placer tes points tournants (accrochés aux points de report)." } else { "Route imposée par la mission." }
        ),
        f.r(14.0),
        MUTED,
    );
    carte_avec_textes(k, f, cartes.nav.clone(), &v, crate::carte_nav::etiquettes_nav(), cliquable, CARTE_L);
    text(
        k,
        "Légende : jaune = agglomération · trait rouge = route principale · tireté bleu = CTR · rouge hachuré = zone interdite · triangle bleu = point de report VFR · magenta = ta route.",
        f.r(13.0),
        MUTED,
    );
}

/// Journal de navigation : une ligne par branche (comme le « log de nav » du pilote).
fn journal_navigation(c: &mut ChildBuilder, f: &Fonts, code: &str, vol: &crate::plan_vol::PlanVol) {
    let a = crate::plan_vol::AvionPlan::depuis(&crate::fleet::aircraft(code));
    let j = crate::plan_vol::journal(vol, &a);
    section(c, f, "JOURNAL DE NAVIGATION", |k| {
        text(
            k,
            &format!(
                "Vitesse propre {:.0} kt · vent {:03.0}° / {:.0} kt · déclinaison négligeable (< 1°) · consommation {:.0} L/h",
                crate::plan_vol::CROISIERE_KT,
                crate::plan_vol::VENT.0,
                crate::plan_vol::VENT.1,
                a.conso_croisiere()
            ),
            f.r(14.0),
            MUTED,
        );
        if j.is_empty() {
            text(k, "Tour de piste : pas de navigation. Choisis un itinéraire ou trace ta route sur la carte.", f.r(15.0), SOFT);
            return;
        }
        let entetes = ["DE", "VERS", "Rv", "X", "Cm", "Vs", "DIST.", "TEMPS", "CARB."];
        let largeurs = [190.0, 190.0, 60.0, 60.0, 60.0, 70.0, 80.0, 80.0, 70.0];
        let ligne_tab = |k: &mut ChildBuilder, cols: Vec<String>, gras: bool, coul: Color| {
            k.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(6.0), ..default() }).with_children(|r| {
                for (t, w) in cols.iter().zip(largeurs) {
                    r.spawn(Node { width: Val::Px(w), ..default() }).with_children(|c| text(c, t, if gras { f.b(13.0) } else { f.r(14.0) }, coul));
                }
            });
        };
        ligne_tab(k, entetes.iter().map(|s| s.to_string()).collect(), true, FAINT);
        let (mut d, mut t, mut l) = (0.0, 0.0, 0.0);
        for b in &j {
            d += b.dist_nm;
            t += b.temps_min;
            l += b.carburant_l;
            ligne_tab(
                k,
                vec![
                    b.de.clone(),
                    b.vers.clone(),
                    format!("{:03.0}°", b.rv),
                    if b.derive.abs() < 0.5 { "0°".into() } else { format!("{:+.0}°", b.derive) },
                    format!("{:03.0}°", b.cm),
                    format!("{:.0} kt", b.vs),
                    format!("{:.1} NM", b.dist_nm),
                    format!("{:.0} min", b.temps_min),
                    format!("{:.1} L", b.carburant_l),
                ],
                false,
                SOFT,
            );
        }
        ligne_tab(
            k,
            vec!["TOTAL".into(), String::new(), String::new(), String::new(), String::new(), String::new(), format!("{d:.1} NM"), format!("{t:.0} min"), format!("{l:.1} L")],
            true,
            WHITE,
        );
        text(k, "Rv : route vraie · X : dérive (+ vent de la droite) · Cm : cap magnétique à afficher · Vs : vitesse sol.", f.r(13.0), MUTED);
    });
}

/// Carte d'approche à vue de Maya-Maya et ses procédures (fictives, pour le jeu).
fn carte_vac(k: &mut ChildBuilder, f: &Fonts, cartes: &crate::carte_nav::Cartes) {
    text(
        k,
        "VAC FCBB Brazzaville Maya-Maya — altitude terrain 1047 ft · piste 05/23 3 300 × 45 m · TWR 118.70 · tour de piste main gauche en 05, main droite en 23, à 2050 ft QNH.",
        f.r(14.0),
        MUTED,
    );
    let v = crate::carte_nav::vac();
    carte_avec_textes(k, f, cartes.vac.clone(), &v, crate::carte_nav::etiquettes_vac(), false, 760.0);
    let bloc = |k: &mut ChildBuilder, titre: &str, lignes: &[&str]| {
        text(k, titre, f.b(15.0), GOLD);
        for l in lignes {
            ligne(k, |r| {
                pill_dot(r, 8.0, GOLD);
                text(r, l, f.r(14.0), SOFT);
            });
        }
    };
    bloc(k, "DÉPART", &[
        "Piste 05 : montée dans l'axe jusqu'à 1 600 ft QNH (500 ft sol), puis virage à gauche.",
        "Sorties de la CTR par les points de report : nord N2 puis N1 ou NE, ouest C puis NW, sud W2 puis W1, est E1 puis B.",
        "Transpondeur 7000, phares allumés ; TWR 118.7 – 121.1, puis APP BRAZZAVILLE 127.1 – 128.9.",
    ]);
    bloc(k, "ARRIVÉE", &[
        "Contact APP 127.1 avant la CTR, puis TWR 118.7. Entrée par N2, E1, C ou W2, puis intégration vent arrière 05 à 2 050 ft QNH.",
        "Vent arrière 05 au nord-ouest de la piste, étape de base, finale à 65 kt pleins volets.",
        "Zone FCP 1 interdite en permanence ; FCD 6, 7 et 8 : activité annoncée par la TWR. Ne pas franchir le fleuve (R. D. Congo).",
    ]);
    bloc(k, "URGENCES", &[
        "Panne moteur au décollage sous 700 ft sol : pas de demi-tour — atterrir droit devant, à ±30° de l'axe.",
        "Panne moteur en vol : 68 kt (finesse max), chercher la piste ou un champ dégagé, check-list redémarrage.",
        "Panne radio : transpondeur 7600, intégration vent arrière, surveiller les signaux lumineux de la tour.",
        "Feu moteur : mixture étouffoir, robinet carburant fermé, master coupé, descente rapide et atterrissage.",
        "Détresse : transpondeur 7700, MAYDAY sur 118.70 ou 121.50.",
    ]);
    text(k, "Points de report et zones relevés sur la VAC officielle (à environ 1 km près), procédures simplifiées pour l'entraînement dans le jeu : ne pas utiliser pour un vol réel.", f.b(13.0), RED);
}

// ---------------------------------------------------------------------------
// Atlas de l'Afrique centrale : carte des aérodromes, liste, VAC et fiche.
// ---------------------------------------------------------------------------
fn atlas_ui(k: &mut ChildBuilder, f: &Fonts, cartes: &crate::carte_nav::Cartes, pays: usize, choisi: Option<&str>) {
    use crate::atlas;
    let iso = pays_atlas(pays);
    let titre = iso.map(atlas::nom_pays).unwrap_or("Afrique centrale (CEEAC)");
    let ads = atlas::aerodromes_de(iso);
    ligne(k, |r| {
        bouton(r, f, "‹", act(Act::AtlasPays(-1)), false);
        r.spawn(Node { min_width: Val::Px(320.0), justify_content: JustifyContent::Center, ..default() })
            .with_children(|t| text(t, &format!("{} · {} aérodromes", titre.to_uppercase(), ads.len()), f.b(17.0), WHITE));
        bouton(r, f, "›", act(Act::AtlasPays(1)), false);
    });
    text(
        k,
        "Carte des aérodromes — clique sur un aérodrome pour ouvrir sa VAC. Cercle plein et croix : international ; cercle et croix : principal ; petit cercle : secondaire.",
        f.r(14.0),
        MUTED,
    );
    if let Some(e) = cartes.atlas_emprise {
        let largeur = if e.h > e.w { 760.0 * e.w as f32 / e.h as f32 * 1.3 } else { 1000.0 };
        carte_image(k, f, cartes.atlas.clone(), (e.w, e.h), atlas::etiquettes_aerodromes(iso, &e), 2, largeur.min(1000.0));
    }
    // Liste : principaux aérodromes en boutons (tous si le pays en a peu).
    let tous = ads.len() <= 70;
    let principaux: Vec<_> = ads.iter().filter(|a| tous || a.categorie >= 2 || a.regulier).collect();
    text(k, &format!("AÉRODROMES ({} affichés sur {})", principaux.len(), ads.len()), f.b(13.0), FAINT);
    k.spawn(Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(8.0), row_gap: Val::Px(8.0), ..default() })
        .with_children(|r| {
            for a in principaux {
                let i = atlas::donnees().aerodromes.iter().position(|x| x.ident == a.ident).unwrap_or(0);
                let nom = a.ville.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| a.nom.clone());
                bouton(r, f, &format!("{} {}", a.ident, nom), act(Act::AtlasAerodrome(i)), Some(a.ident.as_str()) == choisi);
            }
        });
    let Some(a) = choisi.and_then(atlas::aerodrome) else { return };
    // Maya-Maya : la VAC détaillée (points de report, zones, procédures).
    if a.ident == "FCBB" {
        text(k, "BRAZZAVILLE Maya-Maya (FCBB) — VAC détaillée :", f.b(16.0), GOLD);
        carte_vac(k, f, cartes);
        return;
    }
    let nom = a.ville.clone().filter(|s| !s.is_empty()).map(|v| format!("{} / {}", v.to_uppercase(), a.nom)).unwrap_or_else(|| a.nom.clone());
    let iata = a.iata.clone().filter(|s| !s.is_empty()).map(|s| format!(" / {s}")).unwrap_or_default();
    text(k, &format!("VAC — {nom} ({}{iata}) · {}", a.ident, atlas::nom_pays(&a.pays)), f.b(17.0), GOLD);
    let alt = a.altitude_ft.map(|ft| format!("{ft:.0} ft ({:.0} m)", ft * 0.3048)).unwrap_or_else(|| "?".into());
    text(
        k,
        &format!("Altitude terrain {alt} · {:.4}° {}, {:.4}° E · tour de piste standard main gauche à 1 000 ft sol", a.lat.abs(), if a.lat < 0.0 { "S" } else { "N" }, a.lon),
        f.r(14.0),
        MUTED,
    );
    k.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(18.0), ..default() }).with_children(|r| {
        r.spawn(Node { flex_direction: FlexDirection::Column, ..default() })
            .with_children(|c| carte_image(c, f, cartes.vac_ad.clone(), (atlas::VAC_PX, atlas::VAC_PX), atlas::etiquettes_vac(a), 0, 620.0));
        r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), max_width: Val::Px(420.0), ..default() }).with_children(|c| {
            text(c, "PISTES", f.b(14.0), GOLD);
            if a.pistes.is_empty() {
                text(c, "Aucune piste renseignée.", f.r(14.0), SOFT);
            }
            for p in &a.pistes {
                let (_, _, cap) = atlas::extremites(a, p);
                text(
                    c,
                    &format!(
                        "{} · {} × {} m · {} · cap {:03.0}°{}",
                        p.id,
                        p.longueur_m,
                        p.largeur_m,
                        if p.revetement.is_empty() { "?" } else { p.revetement.as_str() },
                        cap,
                        if p.eclairee { " · balisée" } else { "" }
                    ),
                    f.r(14.0),
                    SOFT,
                );
            }
            text(c, "FRÉQUENCES", f.b(14.0), GOLD);
            if a.frequences.is_empty() {
                text(c, "Non renseignées.", f.r(14.0), SOFT);
            }
            for q in &a.frequences {
                let mhz = q.mhz.map(|m| format!("{m:.3}")).unwrap_or_default();
                let nom = q.nom.clone().unwrap_or_default();
                text(c, &format!("{} {mhz} {nom}", q.genre), f.r(14.0), SOFT);
            }
            text(c, "BALISES À MOINS DE 30 NM", f.b(14.0), GOLD);
            let b = atlas::balises_proches(a, 30.0 * 1852.0);
            if b.is_empty() {
                text(c, "Aucune.", f.r(14.0), SOFT);
            }
            for (b, d) in b.iter().take(6) {
                let fr = b.frequence_khz.map(|k| if k > 2000.0 { format!("{:.2} MHz", k / 1000.0) } else { format!("{k:.0} kHz") }).unwrap_or_default();
                text(c, &format!("{} {} {fr} — {} ({d:.0} NM)", b.genre, b.ident, b.nom), f.r(14.0), SOFT);
            }
            text(
                c,
                "Carte générée par le jeu à partir de données publiques (OurAirports, Natural Earth) : pistes et fréquences réelles, tour de piste standard, côte et fleuves indicatifs (précision ≈ 1 km). Ne pas utiliser pour un vol réel.",
                f.b(13.0),
                RED,
            );
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parcours_guide_dans_l_ordre() {
        let lessons = pages::fallback_lessons();
        // Le programme commence par la cellule et finit par les facteurs humains.
        assert_eq!(lessons.first().map(|l| l.code.as_str()), Some("cell-structure"));
        assert_eq!(lessons.last().map(|l| l.code.as_str()), Some("fh-performances"));
        // Chaque module est d'un seul tenant (sinon le parcours ferait des allers-retours).
        let modules = modules_du_programme(&lessons);
        let mut vus: Vec<&str> = Vec::new();
        for l in &lessons {
            if vus.last() != Some(&l.module.as_str()) {
                assert!(!vus.contains(&l.module.as_str()), "module {} coupé en deux", l.module);
                vus.push(&l.module);
            }
        }
        assert_eq!(vus.len(), modules.len());

        // Rien de validé : seule la première leçon est ouverte.
        let mut career = Career::default();
        let pc = parcours(&career, &lessons);
        assert_eq!(pc.suivante, Some(0));
        assert!(pc.ouverte(0) && !pc.ouverte(1));
        assert_eq!(module_en_cours(&pc, &lessons, &modules), 0);

        // Quiz réussi (sans passer par `record_quiz`, qui écrirait la sauvegarde).
        career.quiz_best.push((lessons[0].code.clone(), 80));
        let pc = parcours(&career, &lessons);
        assert!(pc.ouverte(1) && !pc.ouverte(2));
        assert_eq!(pc.suivante, Some(1));
        // Un quiz raté (< 70 %) ne débloque rien.
        career.quiz_best.push((lessons[1].code.clone(), 60));
        assert!(!parcours(&career, &lessons).ouverte(2));

        // Tout validé : programme terminé.
        career.quiz_best.clear();
        for l in &lessons {
            career.quiz_best.push((l.code.clone(), 100));
        }
        let pc = parcours(&career, &lessons);
        assert_eq!(pc.suivante, None);
        assert!(pc.ouverte(lessons.len() - 1));
        assert_eq!(module_en_cours(&pc, &lessons, &modules), modules.len());
    }
}
