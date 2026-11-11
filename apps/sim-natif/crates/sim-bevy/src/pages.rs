//! Pages de l'application — UNE seule page affichée à la fois.
//!
//! Chaque page est un état Bevy (`AppState`) : son interface est créée en
//! entrant dans l'état et détruite en sortant (`StateScoped`). Fond opaque,
//! plein écran : plus aucune superposition. Le HUD et les instruments
//! n'existent que dans l'état `Flight`.
//!
//! ```text
//! Accueil ─► Connexion / Création de compte (ou invité)
//!
//! Menu principal ─┬─ Voler ──► Préparation du vol ──► Vol ◄─► Pause
//!                              ├─ Formation (programme ► leçon ► quiz ► résultat)
//!                              ├─ Carnet de vol
//!                              ├─ Options
//!                              └─ Quitter
//! ```
//! Échap revient toujours à la page précédente.

use bevy::prelude::*;
use fdm::Simulation;

use crate::net;

// ---------------------------------------------------------------------------
// États, ressources, palette.
// ---------------------------------------------------------------------------
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppState {
    /// Page d'accueil (portail APV Flight Academy) — voir `portail.rs`.
    #[default]
    Accueil,
    Login,
    Register,
    /// Saisie du code de confirmation reçu par e-mail ou SMS.
    Verify,
    /// Tableau de bord du pilote (hub) : menu burger + profil (carrière).
    MainMenu,
    Selection,
    Flight,
    Pause,
    Formation,
    /// Choix et briefing d'un vol encadré (mission à objectifs) — voir `career.rs`.
    Mission,
    /// Débriefing d'une mission : note + récompenses — voir `career.rs`.
    Debrief,
    /// Planification d'un vol (activité, avion, jour, heure) — voir `career.rs`.
    Planner,
    Carnet,
    Options,
}

/// Police des pages (Inter). La police par défaut (HUD) est remplacée par FiraMono.
#[derive(Resource)]
pub struct UiFonts {
    pub ui: Handle<Font>,
}

/// Vrai pendant le vol : lu par main.rs (son moteur, caméra des instruments).
#[derive(Resource, Default)]
pub struct InFlight(pub bool);

/// Options du joueur.
#[derive(Resource)]
pub struct GameOptions {
    pub sound_on: bool,
}

impl Default for GameOptions {
    fn default() -> Self {
        Self { sound_on: true }
    }
}

/// Choix faits sur la page « Préparation du vol » (lus par le HUD et le carnet).
#[derive(Resource, Default)]
pub struct Selection {
    pub aircraft_idx: usize,
    pub scenario_idx: usize,
    pub chosen_aircraft: String,
    pub chosen_aircraft_code: String,
    pub chosen_scenario: String,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum FormationView {
    #[default]
    Programme,
    Lecon,
    Quiz,
    Resultat,
}

#[derive(Resource, Default)]
struct Formation {
    view: FormationView,
    index: usize,
    quiz_code: String,
    questions: Vec<LocalQuestion>,
    q_current: usize,
    answers: Vec<usize>,
    score: u32,
}

/// Élément sélectionné dans les pages de type menu.
#[derive(Resource, Default)]
pub(crate) struct MenuCursor {
    pub index: usize,
}

/// Texte principal (dynamique) de la page courante.
#[derive(Component)]
pub(crate) struct PageBody;

/// Ligne d'état sous le titre (élève connecté, serveur…).
#[derive(Component)]
struct PageSubtitle;

/// Entrée d'un menu (surlignée quand elle est sélectionnée).
#[derive(Component)]
struct MenuItem {
    index: usize,
    label: String,
}

pub(crate) const BG: Color = Color::srgb(0.035, 0.05, 0.085);
pub(crate) const CARD: Color = Color::srgb(0.075, 0.10, 0.16);
pub(crate) const BORDER: Color = Color::srgb(0.17, 0.24, 0.36);
pub(crate) const TEXT: Color = Color::srgb(0.93, 0.95, 0.98);
pub(crate) const MUTED: Color = Color::srgb(0.58, 0.64, 0.74);
pub(crate) const ACCENT: Color = Color::srgb(0.36, 0.70, 1.0);

// ---------------------------------------------------------------------------
// Plugin.
// ---------------------------------------------------------------------------
pub struct PagesPlugin;

impl Plugin for PagesPlugin {
    fn build(&self, app: &mut App) {
        // Polices : la police par défaut de Bevy ne couvre que l'ASCII. On la
        // remplace par FiraMono complète (HUD, instruments) et on charge Inter
        // pour les pages. Fait ici (construction) : l'état initial entre avant
        // le Startup, la première page a donc besoin des polices tout de suite.
        let ui = {
            let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
            let mono = Font::try_from_bytes(include_bytes!("../assets/fonts/FiraMono-Medium.ttf").to_vec())
                .expect("police FiraMono invalide");
            fonts.insert(&Handle::<Font>::default(), mono);
            let inter = Font::try_from_bytes(include_bytes!("../assets/fonts/Inter-Regular.ttf").to_vec())
                .expect("police Inter invalide");
            fonts.add(inter)
        };

        // Page de départ : l'accueil, sauf ACADEMIE_PAGE=connexion|inscription|code|tableau (dev).
        let initial = match std::env::var("ACADEMIE_PAGE").as_deref() {
            Ok("connexion") => AppState::Login,
            Ok("inscription") => AppState::Register,
            Ok("code") => AppState::Verify,
            Ok("tableau") => AppState::MainMenu,
            Ok("planifier") => AppState::Planner,
            Ok("vol") => AppState::Flight,
            _ => AppState::Accueil,
        };
        app.insert_resource(UiFonts { ui })
            .insert_state(initial)
            .enable_state_scoped_entities::<AppState>()
            .init_resource::<InFlight>()
            .init_resource::<GameOptions>()
            .init_resource::<Selection>()
            .init_resource::<Formation>()
            .init_resource::<OpenLesson>()
            .init_resource::<MenuCursor>()
            .add_plugins(crate::portail::PortailPlugin)
            .add_plugins(crate::career::CareerPlugin)
            .add_plugins(crate::dashboard::DashboardPlugin)
            .add_systems(OnEnter(AppState::Selection), enter_selection)
            .add_systems(OnEnter(AppState::Pause), enter_pause)
            .add_systems(OnEnter(AppState::Formation), enter_formation)
            .add_systems(OnEnter(AppState::Carnet), enter_carnet)
            .add_systems(OnEnter(AppState::Options), enter_options)
            .add_systems(Update, (track_in_flight, update_subtitle, highlight_menu))
            .add_systems(
                Update,
                (selection_input, update_selection_page).chain().run_if(in_state(AppState::Selection)),
            )
            .add_systems(Update, flight_pause_input.run_if(in_state(AppState::Flight)))
            .add_systems(Update, pause_input.run_if(in_state(AppState::Pause)))
            .add_systems(
                Update,
                (formation_input, update_formation_page).chain().run_if(in_state(AppState::Formation)),
            )
            .add_systems(Update, (carnet_input, update_carnet_page).chain().run_if(in_state(AppState::Carnet)))
            .add_systems(Update, (options_input, options_labels).chain().run_if(in_state(AppState::Options)));
    }
}

// ---------------------------------------------------------------------------
// Cadre commun d'une page : fond opaque plein écran, titre, ligne d'état,
// carte centrale (contenu), aide en bas.
// ---------------------------------------------------------------------------
pub(crate) fn spawn_page(
    commands: &mut Commands,
    fonts: &UiFonts,
    state: AppState,
    title: &str,
    hint: &str,
    content: impl FnOnce(&mut ChildBuilder),
) {
    let font = |size: f32| TextFont { font: fonts.ui.clone(), font_size: size, ..default() };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(BG),
            StateScoped(state),
        ))
        .with_children(|root| {
            root.spawn((Text::new("ACADÉMIE DE PILOTAGE"), font(15.0), TextColor(ACCENT)));
            root.spawn((Text::new(title), font(38.0), TextColor(TEXT)));
            root.spawn((Text::new(""), font(15.0), TextColor(MUTED), PageSubtitle));
            root.spawn((
                Node {
                    width: Val::Px(860.0),
                    min_height: Val::Px(280.0),
                    padding: UiRect::all(Val::Px(30.0)),
                    margin: UiRect::vertical(Val::Px(10.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(12.0),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(CARD),
                BorderColor(BORDER),
                BorderRadius::all(Val::Px(14.0)),
            ))
            .with_children(content);
            root.spawn((Text::new(hint), font(14.0), TextColor(MUTED)));
        });
}

pub(crate) fn body_text(p: &mut ChildBuilder, ui: &Handle<Font>, size: f32) {
    p.spawn((
        Text::new(""),
        TextFont { font: ui.clone(), font_size: size, ..default() },
        TextColor(TEXT),
        PageBody,
    ));
}

pub(crate) fn menu_items(p: &mut ChildBuilder, ui: &Handle<Font>, labels: &[&str]) {
    for (i, label) in labels.iter().enumerate() {
        p.spawn((
            Text::new(*label),
            TextFont { font: ui.clone(), font_size: 26.0, ..default() },
            TextColor(TEXT),
            MenuItem { index: i, label: label.to_string() },
        ));
    }
}

/// N'écrit le texte que s'il a changé (évite de refaire la mise en page).
pub(crate) fn set_body(q: &mut Query<&mut Text, With<PageBody>>, s: String) {
    for mut t in q.iter_mut() {
        if t.0 != s {
            t.0 = s.clone();
        }
    }
}

fn nav(keys: &ButtonInput<KeyCode>, cursor: &mut MenuCursor, n: usize) {
    let n = n.max(1);
    if keys.just_pressed(KeyCode::ArrowDown) {
        cursor.index = (cursor.index + 1) % n;
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        cursor.index = (cursor.index + n - 1) % n;
    }
}

pub(crate) fn enter_pressed(keys: &ButtonInput<KeyCode>) -> bool {
    keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter)
}

pub(crate) fn decimal(x: f64, digits: usize) -> String {
    format!("{x:.digits$}").replace('.', ",")
}

// ---------------------------------------------------------------------------
// Systèmes communs.
// ---------------------------------------------------------------------------
fn track_in_flight(state: Res<State<AppState>>, mut in_flight: ResMut<InFlight>) {
    let v = *state.get() == AppState::Flight;
    if in_flight.0 != v {
        in_flight.0 = v;
    }
}

fn update_subtitle(session: Res<net::Session>, mut q: Query<&mut Text, With<PageSubtitle>>) {
    if q.is_empty() {
        return;
    }
    let s = if session.is_authed() {
        match session.syllabus_pct() {
            Some(p) => format!("Élève : {}   ·   cursus {} %", session.username(), p),
            None => format!("Élève : {}", session.username()),
        }
    } else {
        "Mode invité — la progression n'est pas enregistrée".to_string()
    };
    for mut t in &mut q {
        if t.0 != s {
            t.0 = s.clone();
        }
    }
}

fn highlight_menu(cursor: Res<MenuCursor>, mut q: Query<(&MenuItem, &mut Text, &mut TextColor)>) {
    for (item, mut text, mut color) in &mut q {
        let selected = item.index == cursor.index;
        let s = if selected { format!("▶   {}", item.label) } else { format!("      {}", item.label) };
        if text.0 != s {
            text.0 = s;
        }
        let c = if selected { ACCENT } else { TEXT };
        if color.0 != c {
            color.0 = c;
        }
    }
}

// ---------------------------------------------------------------------------
// Page : Préparation du vol (avion + scénario).
// ---------------------------------------------------------------------------
/// Avions locaux : la flotte lue dans les fichiers `avion.toml` (voir `fleet.rs`).
fn default_aircraft() -> Vec<(String, String)> {
    crate::fleet::liste()
}

fn default_scenarios() -> Vec<String> {
    vec!["Tour de piste".to_string(), "Approche ILS".to_string(), "VFR de nuit".to_string()]
}

/// Avions (libellé, code), scénarios et ligne d'état, selon le serveur.
pub(crate) fn catalog_lists(backend: &net::Backend) -> (Vec<(String, String)>, Vec<String>, String) {
    match &backend.status {
        net::BackendStatus::Online(d) if !d.aircraft.is_empty() => {
            let ac = d.aircraft.iter().map(|a| (a.name.clone(), a.code.clone())).collect();
            let sc = if d.scenarios.is_empty() {
                default_scenarios()
            } else {
                d.scenarios.iter().map(|s| s.title.clone()).collect()
            };
            (ac, sc, "Catalogue du serveur".to_string())
        }
        net::BackendStatus::Connecting => {
            (default_aircraft(), default_scenarios(), "Connexion au serveur…".to_string())
        }
        _ => (default_aircraft(), default_scenarios(), "Catalogue local (hors ligne)".to_string()),
    }
}

fn enter_selection(mut commands: Commands, fonts: Res<UiFonts>) {
    let ui = fonts.ui.clone();
    spawn_page(
        &mut commands,
        &fonts,
        AppState::Selection,
        "Préparation du vol",
        "↑ / ↓ : avion   ·   ← / → : scénario   ·   Entrée : décoller   ·   Échap : retour",
        |p| body_text(p, &ui, 21.0),
    );
}

#[allow(clippy::too_many_arguments)]
fn selection_input(
    keys: Res<ButtonInput<KeyCode>>,
    backend: Res<net::Backend>,
    mut sel: ResMut<Selection>,
    mut sim: ResMut<crate::Sim>,
    mut flight: ResMut<crate::FlightInput>,
    mut landing: ResMut<crate::Landing>,
    mut next: ResMut<NextState<AppState>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(AppState::MainMenu);
        return;
    }
    let (aircraft, scenarios, _) = catalog_lists(&backend);
    let (na, ns) = (aircraft.len().max(1), scenarios.len().max(1));
    if keys.just_pressed(KeyCode::ArrowDown) {
        sel.aircraft_idx = (sel.aircraft_idx + 1) % na;
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        sel.aircraft_idx = (sel.aircraft_idx + na - 1) % na;
    }
    if keys.just_pressed(KeyCode::ArrowRight) {
        sel.scenario_idx = (sel.scenario_idx + 1) % ns;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) {
        sel.scenario_idx = (sel.scenario_idx + ns - 1) % ns;
    }
    if enter_pressed(&keys) {
        let (label, code) = aircraft
            .get(sel.aircraft_idx.min(na - 1))
            .cloned()
            .unwrap_or_else(|| ("Cessna 172 Skyhawk".to_string(), "C172".to_string()));
        sel.chosen_aircraft = label;
        sel.chosen_aircraft_code = code.clone();
        sel.chosen_scenario = scenarios.get(sel.scenario_idx.min(ns - 1)).cloned().unwrap_or_default();

        // Nouveau vol propre : avion choisi, au sol, commandes et suivi remis à zéro.
        sim.0 = Simulation::new(crate::fleet::aircraft(&code), fdm::State::on_ground())
            .with_weather(crate::default_weather());
        *flight = crate::FlightInput::default();
        *landing = crate::Landing::default();
        next.set(AppState::Flight);
    }
}

fn update_selection_page(sel: Res<Selection>, backend: Res<net::Backend>, mut q: Query<&mut Text, With<PageBody>>) {
    let (aircraft, scenarios, status) = catalog_lists(&backend);
    let mut s = String::from("AVION\n");
    for (i, (label, code)) in aircraft.iter().enumerate() {
        if i == sel.aircraft_idx {
            s.push_str(&format!("▶   {label}   ({code})\n"));
        } else {
            s.push_str(&format!("      {label}   ({code})\n"));
        }
    }
    s.push_str("\nSCÉNARIO\n");
    for (i, name) in scenarios.iter().enumerate() {
        if i == sel.scenario_idx {
            s.push_str(&format!("▶   {name}\n"));
        } else {
            s.push_str(&format!("      {name}\n"));
        }
    }
    s.push_str(&format!("\n{status}"));
    set_body(&mut q, s);
}

// ---------------------------------------------------------------------------
// Vol → Pause.
// ---------------------------------------------------------------------------
fn flight_pause_input(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    mut next: ResMut<NextState<AppState>>,
) {
    let pad = gamepads.iter().any(|g| g.just_pressed(GamepadButton::Start));
    if keys.just_pressed(KeyCode::Escape) || pad {
        next.set(AppState::Pause);
    }
}

const PAUSE_ITEMS: [&str; 2] = ["Reprendre le vol", "Menu principal"];

fn enter_pause(mut commands: Commands, fonts: Res<UiFonts>, mut cursor: ResMut<MenuCursor>) {
    cursor.index = 0;
    let ui = fonts.ui.clone();
    spawn_page(
        &mut commands,
        &fonts,
        AppState::Pause,
        "Pause",
        "↑ / ↓ : choisir   ·   Entrée : valider   ·   Échap : reprendre",
        |p| menu_items(p, &ui, &PAUSE_ITEMS),
    );
}

fn pause_input(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    mut cursor: ResMut<MenuCursor>,
    mut next: ResMut<NextState<AppState>>,
) {
    let pad = gamepads.iter().any(|g| g.just_pressed(GamepadButton::Start));
    if keys.just_pressed(KeyCode::Escape) || pad {
        next.set(AppState::Flight);
        return;
    }
    nav(&keys, &mut cursor, PAUSE_ITEMS.len());
    if enter_pressed(&keys) {
        match cursor.index {
            0 => next.set(AppState::Flight),
            _ => next.set(AppState::MainMenu),
        }
    }
}

// ---------------------------------------------------------------------------
// Page : Formation (salle de classe) — programme ► leçon ► quiz ► résultat.
// ---------------------------------------------------------------------------
/// Question de quiz locale (avec la bonne réponse) : jouable hors ligne ; la
/// note officielle est recalculée par le serveur quand l'élève est connecté.
#[derive(Clone)]
struct LocalQuestion {
    prompt: String,
    choices: Vec<String>,
    correct: usize,
}

/// Banque de quiz locale, par code de leçon (miroir du jeu de données serveur).
fn quiz_for(code: &str) -> Vec<LocalQuestion> {
    let q = |prompt: &str, choices: &[&str], correct: usize| LocalQuestion {
        prompt: prompt.to_string(),
        choices: choices.iter().map(|s| s.to_string()).collect(),
        correct,
    };
    match code {
        "aero-portance" => vec![
            q(
                "Que se passe-t-il au-delà de l'incidence critique ?",
                &["La portance augmente encore", "La portance s'effondre (décrochage)", "La traînée disparaît", "Rien de particulier"],
                1,
            ),
            q(
                "De quoi dépend la pression dynamique ?",
                &["De la couleur de l'avion", "Du carré de la vitesse-air", "De l'heure de la journée", "Du poids seul"],
                1,
            ),
        ],
        "meteo-vent" => vec![
            q("Un vent debout rend la vitesse-air :", &["Plus faible", "Identique", "Plus élevée", "Nulle"], 2),
            q(
                "Un altimètre mal calé (QNH réglé trop bas) indique une altitude :",
                &["Exacte", "Plus élevée que la réalité", "Plus faible que la réalité", "Négative"],
                2,
            ),
        ],
        "proc-ils" => vec![q(
            "Sur les PAPI, « deux blancs, deux rouges » signifie :",
            &["Trop haut", "Trop bas", "Sur le plan", "Hors service"],
            2,
        )],
        _ => vec![],
    }
}

/// Leçons locales de secours quand le serveur est injoignable.
fn fallback_lessons() -> Vec<net::LessonDto> {
    let l = |code: &str, module: &str, title: &str, content: &str, scn: Option<&str>| net::LessonDto {
        code: code.to_string(),
        module: module.to_string(),
        title: title.to_string(),
        summary: Some(content.to_string()),
        content: Some(content.to_string()),
        scenario_code: scn.map(|s| s.to_string()),
    };
    vec![
        l("aero-portance", "AERODYNAMIQUE", "Portance et décrochage",
          "La portance dépend de la pression dynamique (½·ρ·V²), de la surface alaire et du coefficient de portance, qui croît avec l'incidence jusqu'à une valeur critique. Au-delà, l'écoulement décolle : la portance s'effondre (décrochage). On le repousse en abaissant l'incidence.",
          Some("FIRST_SOLO")),
        l("meteo-vent", "METEO", "Vent, QNH et vitesse-air",
          "Les forces dépendent de la vitesse-air (par rapport à l'air), pas de la vitesse sol : un vent debout l'augmente, un vent arrière la diminue. L'altimètre se cale sur une pression (QNH) ; mal calé, il indique une altitude fausse (environ 27 ft par hPa).",
          None),
        l("sys-moteur", "SYSTEMES", "Moteur, hélice et carburant",
          "L'hélice transforme la puissance en poussée, qui chute avec la vitesse. Le carburant se consomme selon le régime et allège l'avion ; réservoir vide, c'est la panne sèche. Une panne moteur impose un plané à la finesse maximale.",
          None),
        l("proc-ils", "PROCEDURES", "Approche ILS",
          "L'ILS guide vers la piste : le localizer donne l'alignement, le glide le plan de descente (environ 3°). On centre la croix de guidage ; les PAPI confirment le plan (deux blancs, deux rouges = sur le plan).",
          Some("ILS_APPROACH")),
    ]
}

pub(crate) fn formation_lessons(backend: &net::Backend) -> Vec<net::LessonDto> {
    match &backend.status {
        net::BackendStatus::Online(d) if !d.lessons.is_empty() => d.lessons.clone(),
        _ => fallback_lessons(),
    }
}

pub(crate) fn module_label(m: &str) -> &str {
    match m {
        "AERODYNAMIQUE" => "Aérodynamique",
        "METEO" => "Météorologie",
        "NAVIGATION" => "Navigation",
        "SYSTEMES" => "Systèmes avion",
        "PROCEDURES" => "Procédures",
        _ => m,
    }
}

/// Leçon à ouvrir en entrant dans la Formation (posée par le tableau de bord) :
/// (code de la leçon, démarrer directement le quiz ?).
#[derive(Resource, Default)]
pub(crate) struct OpenLesson(pub Option<(String, bool)>);

/// Nombre de questions du quiz d'une leçon (0 = pas de quiz).
pub(crate) fn quiz_len(code: &str) -> usize {
    quiz_for(code).len()
}

fn enter_formation(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    backend: Res<net::Backend>,
    mut open: ResMut<OpenLesson>,
    mut formation: ResMut<Formation>,
) {
    formation.view = FormationView::Programme;
    if let Some((code, quiz)) = open.0.take() {
        let lessons = formation_lessons(&backend);
        if let Some(idx) = lessons.iter().position(|l| l.code == code) {
            formation.index = idx;
            formation.view = FormationView::Lecon;
            let qs = quiz_for(&code);
            if quiz && !qs.is_empty() {
                formation.quiz_code = code;
                formation.questions = qs;
                formation.q_current = 0;
                formation.answers.clear();
                formation.score = 0;
                formation.view = FormationView::Quiz;
            }
        }
    }
    let ui = fonts.ui.clone();
    spawn_page(
        &mut commands,
        &fonts,
        AppState::Formation,
        "Formation",
        "Échap : revenir en arrière",
        |p| body_text(p, &ui, 19.0),
    );
}

fn formation_input(
    keys: Res<ButtonInput<KeyCode>>,
    backend: Res<net::Backend>,
    session: Res<net::Session>,
    mut f: ResMut<Formation>,
    mut career: ResMut<crate::career::Career>,
    mut next: ResMut<NextState<AppState>>,
) {
    let lessons = formation_lessons(&backend);
    let n = lessons.len().max(1);
    let back = keys.just_pressed(KeyCode::Escape);
    let enter = enter_pressed(&keys);

    match f.view {
        FormationView::Programme => {
            if back {
                next.set(AppState::MainMenu);
                return;
            }
            if keys.just_pressed(KeyCode::ArrowDown) {
                f.index = (f.index + 1) % n;
            }
            if keys.just_pressed(KeyCode::ArrowUp) {
                f.index = (f.index + n - 1) % n;
            }
            if enter {
                f.view = FormationView::Lecon;
            }
        }
        FormationView::Lecon => {
            if back {
                f.view = FormationView::Programme;
            } else if enter {
                let idx = f.index.min(lessons.len().saturating_sub(1));
                if let Some(l) = lessons.get(idx) {
                    let qs = quiz_for(&l.code);
                    if !qs.is_empty() {
                        f.quiz_code = l.code.clone();
                        f.questions = qs;
                        f.q_current = 0;
                        f.answers.clear();
                        f.score = 0;
                        f.view = FormationView::Quiz;
                    }
                }
            }
        }
        FormationView::Quiz => {
            if back {
                f.view = FormationView::Lecon; // abandon du quiz
                return;
            }
            let pick = [
                (KeyCode::Digit1, KeyCode::Numpad1),
                (KeyCode::Digit2, KeyCode::Numpad2),
                (KeyCode::Digit3, KeyCode::Numpad3),
                (KeyCode::Digit4, KeyCode::Numpad4),
            ]
            .iter()
            .position(|(a, b)| keys.just_pressed(*a) || keys.just_pressed(*b));
            if let Some(p) = pick {
                let cur = f.q_current;
                if f.questions.get(cur).is_some_and(|q| p < q.choices.len()) {
                    f.answers.push(p);
                    f.q_current += 1;
                    if f.q_current >= f.questions.len() {
                        let correct = f
                            .answers
                            .iter()
                            .zip(f.questions.iter())
                            .filter(|(a, q)| **a == q.correct)
                            .count();
                        f.score = (100 * correct / f.questions.len().max(1)) as u32;
                        // Envoi au serveur : correction officielle + progression.
                        let answers: Vec<i32> = f.answers.iter().map(|&a| a as i32).collect();
                        session.submit_quiz(&f.quiz_code, answers);
                        // Suivi local (tableau de bord : quiz en attente, leçon en cours).
                        career.record_quiz(&f.quiz_code, f.score);
                        f.view = FormationView::Resultat;
                    }
                }
            }
        }
        FormationView::Resultat => {
            if enter || back {
                f.view = FormationView::Lecon;
            }
        }
    }
}

fn update_formation_page(
    f: Res<Formation>,
    backend: Res<net::Backend>,
    session: Res<net::Session>,
    mut q: Query<&mut Text, With<PageBody>>,
) {
    let lessons = formation_lessons(&backend);
    let idx = f.index.min(lessons.len().saturating_sub(1));

    let s = match f.view {
        FormationView::Programme => {
            let mut s = String::from("PROGRAMME\n");
            let mut module = String::new();
            for (i, l) in lessons.iter().enumerate() {
                if l.module != module {
                    module = l.module.clone();
                    s.push_str(&format!("\n{}\n", module_label(&module).to_uppercase()));
                }
                let quiz = if quiz_for(&l.code).is_empty() { "" } else { "   · quiz" };
                if i == idx {
                    s.push_str(&format!("▶   {}{}\n", l.title, quiz));
                } else {
                    s.push_str(&format!("      {}{}\n", l.title, quiz));
                }
            }
            s.push_str("\n↑ / ↓ : choisir une leçon   ·   Entrée : ouvrir le cours");
            s
        }
        FormationView::Lecon => match lessons.get(idx) {
            Some(l) => {
                let mut s = format!("{}\n{}\n\n", l.title.to_uppercase(), module_label(&l.module));
                s.push_str(l.content.as_deref().or(l.summary.as_deref()).unwrap_or(""));
                if let Some(scn) = &l.scenario_code {
                    s.push_str(&format!("\n\nExercice pratique associé : scénario « {scn} »"));
                }
                let n = quiz_for(&l.code).len();
                if n > 0 {
                    s.push_str(&format!("\n\nEntrée : passer le quiz ({n} questions)"));
                } else {
                    s.push_str("\n\nPas de quiz pour cette leçon.");
                }
                s
            }
            None => "Aucune leçon disponible.".to_string(),
        },
        FormationView::Quiz => {
            let total = f.questions.len();
            let cur = f.q_current.min(total.saturating_sub(1));
            let mut s = format!("QUIZ   ·   question {} sur {}\n\n", cur + 1, total);
            if let Some(qq) = f.questions.get(cur) {
                s.push_str(&qq.prompt);
                s.push_str("\n\n");
                for (i, c) in qq.choices.iter().enumerate() {
                    s.push_str(&format!("   {}.   {}\n", i + 1, c));
                }
            }
            s.push_str("\nTape le numéro de ta réponse (1 à 4)");
            s
        }
        FormationView::Resultat => {
            let passed = f.score >= 70;
            let verdict = if passed { "Réussi — leçon validée" } else { "Pas encore — 70 % requis" };
            let saved = if session.is_authed() {
                "Résultat enregistré dans ton cursus."
            } else {
                "Mode invité : résultat non enregistré."
            };
            format!(
                "RÉSULTAT DU QUIZ\n\n{} %\n{}\n\n{}\n\nEntrée : revenir au cours",
                f.score, verdict, saved
            )
        }
    };
    set_body(&mut q, s);
}

// ---------------------------------------------------------------------------
// Page : Carnet de vol.
// ---------------------------------------------------------------------------
fn enter_carnet(mut commands: Commands, fonts: Res<UiFonts>, session: Res<net::Session>) {
    session.fetch_carnet();
    let ui = fonts.ui.clone();
    spawn_page(
        &mut commands,
        &fonts,
        AppState::Carnet,
        "Carnet de vol",
        "R : actualiser   ·   Échap : retour",
        |p| body_text(p, &ui, 19.0),
    );
}

fn carnet_input(
    keys: Res<ButtonInput<KeyCode>>,
    session: Res<net::Session>,
    mut next: ResMut<NextState<AppState>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(AppState::MainMenu);
    } else if keys.just_pressed(KeyCode::KeyR) {
        session.fetch_carnet();
    }
}

fn update_carnet_page(session: Res<net::Session>, mut q: Query<&mut Text, With<PageBody>>) {
    let s = if !session.is_authed() {
        "Tu joues en invité : tes vols ne sont pas enregistrés.\n\nConnecte-toi (Options → Se connecter) pour tenir ton carnet de vol et suivre ta progression.".to_string()
    } else {
        match session.carnet() {
            net::CarnetState::Idle | net::CarnetState::Loading => "Chargement du carnet…".to_string(),
            net::CarnetState::Error => "Impossible de joindre le serveur. R pour réessayer.".to_string(),
            net::CarnetState::Ready(d) => {
                let best = d
                    .stats
                    .best_landing_fpm
                    .map(|v| format!("{v:.0} ft/min"))
                    .unwrap_or_else(|| "—".to_string());
                let mut s = format!(
                    "Vols : {}      Heures : {} h      Meilleur poser : {}      Scénarios : {}\nCursus : {} %\n\nDERNIERS VOLS\n",
                    d.stats.flights,
                    decimal(d.stats.total_hours, 1),
                    best,
                    d.stats.scenarios_completed,
                    session.syllabus_pct().unwrap_or(0)
                );
                if d.flights.is_empty() {
                    s.push_str("Aucun vol pour l'instant — va voler !");
                }
                for fl in d.flights.iter().take(8) {
                    let date: String = fl.at.chars().take(10).collect();
                    let sink = fl.landing_sink_fpm.map(|v| format!("{v:.0} ft/min")).unwrap_or_else(|| "—".to_string());
                    s.push_str(&format!(
                        "{}   ·   {}   ·   {} min   ·   poser {}   ·   {}\n",
                        fl.aircraft_code,
                        fl.scenario_code.clone().unwrap_or_default(),
                        decimal(fl.duration_minutes, 1),
                        sink,
                        date
                    ));
                }
                s
            }
        }
    };
    set_body(&mut q, s);
}

// ---------------------------------------------------------------------------
// Page : Options.
// ---------------------------------------------------------------------------
const OPTIONS_COUNT: usize = 4;
const CONTROLS_HELP: &str = "COMMANDES DE VOL\n\
↑ / ↓ tangage   ·   ← / → roulis   ·   Q / E palonnier   ·   Z / X gaz\n\
F volets   ·   G train   ·   Espace frein de parking   ·   C / V vue cockpit / extérieure\n\
[ / ] trim   ·   , / . calage QNH   ·   R plein   ·   K panne moteur\n\
I conditions givrantes   ·   H dégivrer   ·   M interrupteur général   ·   Échap pause\n\
Manette : sticks, gâchettes (gaz) et Start (pause).   ·   F3 : images par seconde\n\
Touches et manette modifiables dans %APPDATA%\\academie-pilotage\\controls.toml (valeurs par défaut ci-dessus).";

fn enter_options(mut commands: Commands, fonts: Res<UiFonts>, mut cursor: ResMut<MenuCursor>) {
    cursor.index = 0;
    let ui = fonts.ui.clone();
    spawn_page(
        &mut commands,
        &fonts,
        AppState::Options,
        "Options",
        "↑ / ↓ : choisir   ·   Entrée : modifier   ·   Échap : retour",
        |p| {
            menu_items(p, &ui, &["Son", "Graphismes", "Compte", "Retour au menu"]);
            p.spawn(Node { height: Val::Px(16.0), ..default() });
            p.spawn((
                Text::new(CONTROLS_HELP),
                TextFont { font: ui.clone(), font_size: 15.0, ..default() },
                TextColor(MUTED),
            ));
            // Crédits des modèles 3D (exigés par leurs licences, ex. CC-BY).
            let credits = crate::fleet::credits();
            if !credits.is_empty() {
                p.spawn(Node { height: Val::Px(10.0), ..default() });
                p.spawn((
                    Text::new(format!("CRÉDITS DES MODÈLES 3D\n{}", credits.join("\n"))),
                    TextFont { font: ui.clone(), font_size: 13.0, ..default() },
                    TextColor(MUTED),
                ));
            }
        },
    );
}

fn options_input(
    keys: Res<ButtonInput<KeyCode>>,
    session: Res<net::Session>,
    mut opts: ResMut<GameOptions>,
    mut gfx: ResMut<crate::render::Graphics>,
    mut cursor: ResMut<MenuCursor>,
    mut next: ResMut<NextState<AppState>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(AppState::MainMenu);
        return;
    }
    nav(&keys, &mut cursor, OPTIONS_COUNT);
    if enter_pressed(&keys) {
        match cursor.index {
            0 => opts.sound_on = !opts.sound_on,
            1 => gfx.preset = gfx.preset.next(),
            2 => {
                if session.is_authed() {
                    session.logout();
                    next.set(AppState::Accueil);
                } else {
                    next.set(AppState::Login);
                }
            }
            _ => next.set(AppState::MainMenu),
        }
    }
}

/// Libellés dynamiques des options (état du son, compte connecté).
fn options_labels(
    opts: Res<GameOptions>,
    gfx: Res<crate::render::Graphics>,
    session: Res<net::Session>,
    mut q: Query<&mut MenuItem>,
) {
    for mut item in &mut q {
        let label = match item.index {
            0 => format!("Son : {}", if opts.sound_on { "activé" } else { "coupé" }),
            1 => format!("Graphismes : {}", gfx.preset.label()),
            2 => {
                if session.is_authed() {
                    format!("Se déconnecter ({})", session.username())
                } else {
                    "Se connecter".to_string()
                }
            }
            _ => "Retour au menu".to_string(),
        };
        if item.label != label {
            item.label = label;
        }
    }
}
