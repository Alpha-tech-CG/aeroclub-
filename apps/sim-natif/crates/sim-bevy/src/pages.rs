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
    /// Cours en salle de classe (scène 3D : élèves assis, instructeur au
    /// tableau, narration) — voir `salle_cours.rs`.
    Cours,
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

/// Élément sélectionné dans les pages de type menu.
#[derive(Resource, Default)]
pub(crate) struct MenuCursor {
    pub index: usize,
}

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
            Ok("cours") => AppState::Formation,
            Ok("salle") => AppState::Cours,
            Ok("missions") => AppState::Mission,
            Ok("carnet") => AppState::Carnet,
            Ok("parametres") => AppState::Options,
            Ok("libre") => AppState::Selection,
            Ok("debrief") => AppState::Debrief,
            _ => AppState::Accueil,
        };
        app.insert_resource(UiFonts { ui })
            .insert_state(initial)
            .enable_state_scoped_entities::<AppState>()
            .init_resource::<InFlight>()
            .init_resource::<GameOptions>()
            .init_resource::<Selection>()
            .init_resource::<OpenLesson>()
            .init_resource::<CoursOuvert>()
            .init_resource::<MenuCursor>()
            .add_plugins(crate::portail::PortailPlugin)
            .add_plugins(crate::career::CareerPlugin)
            .add_plugins(crate::dashboard::DashboardPlugin)
            .add_systems(OnEnter(AppState::Pause), enter_pause)
            .add_systems(Update, (track_in_flight, update_subtitle, highlight_menu))
            .add_systems(Update, flight_pause_input.run_if(in_state(AppState::Flight)))
            .add_systems(Update, pause_input.run_if(in_state(AppState::Pause)))
            // Pages Cours, Vol libre, Carnet, Options… : voir `screens.rs`.
            .add_plugins(crate::screens::ScreensPlugin);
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
pub(crate) struct LocalQuestion {
    pub(crate) prompt: String,
    pub(crate) choices: Vec<String>,
    pub(crate) correct: usize,
}

/// Banque de quiz locale, par code de leçon (miroir du jeu de données serveur).
pub(crate) fn quiz_for(code: &str) -> Vec<LocalQuestion> {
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
                "Où l'air est-il le plus rapide, et la pression la plus basse ?",
                &["Sous l'aile", "Sur le dessus de l'aile", "Loin de l'aile", "Au bord de fuite seulement"],
                1,
            ),
            q(
                "La résultante aérodynamique se décompose en :",
                &["Poids et portance", "Portance et traînée", "Traînée et poussée", "Portance et poussée"],
                1,
            ),
            q("La traînée induite est surtout forte :", &["À grande vitesse", "À basse vitesse et forte incidence", "En descente rapide", "Moteur coupé"], 1),
            q("L'effet de sol se manifeste :", &["En haute altitude", "Loin de tout relief", "Près du sol, à moins d'une envergure", "Seulement la nuit"], 2),
            q("En virage, la vitesse de décrochage :", &["Diminue", "Ne change pas", "Augmente avec l'inclinaison", "Devient nulle"], 2),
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
        "comm-radio" => vec![
            q("En radio, la lettre « G » se dit :", &["Gamma", "Golf", "George", "Gustave"], 1),
            q("Pour faire répéter un message mal compris, on dit :", &["Terminé", "Répétez", "Collationnez", "Attendez"], 1),
            q("Un message de détresse commence par :", &["PAN PAN", "SÉCURITÉ", "MAYDAY", "ATTENTION"], 2),
            q("En cas de panne radio, on affiche au transpondeur :", &["7500", "7600", "7700", "7000"], 1),
            q("Collationner (readback), c'est :", &["Couper la radio", "Répéter la clairance reçue pour confirmation", "Changer de fréquence", "Appeler la détresse"], 1),
            q("En aéronautique, l'heure est donnée en :", &["Heure locale", "UTC (Zulu)", "Heure du départ", "Fuseau de l'aérodrome"], 1),
            q("L'ATIS donne, entre autres :", &["Le plan de vol des autres", "Piste, vent, QNH, température", "La position radar", "Les NOTAM du pays"], 1),
            q("Le QNH réglé à l'altimètre fait afficher :", &["Zéro au sol", "L'altitude réelle (et l'altitude du terrain au sol)", "La hauteur au-dessus du sol", "Le niveau de vol"], 1),
        ],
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
        l("aero-portance", "AERODYNAMIQUE", "Comment l'avion vole",
          "Dans l'ordre du Manuel du pilote : l'écoulement de l'air autour du profil, la relation entre vitesse et pression, la naissance de la portance et sa décomposition en portance et traînée, la traînée induite, l'effet de sol et la turbulence de sillage, puis le décrochage (incidence critique) et le lien entre facteur de charge et vitesse de décrochage.",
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
        l("comm-radio", "COMMUNICATIONS", "Radiotéléphonie",
          "La radiotéléphonie permet au pilote et aux organismes au sol de se comprendre vite et sans ambiguïté : on écoute avant d'émettre, on parle clair et bref, et on collationne les messages importants. Le cours couvre l'alphabet phonétique OACI, la prononciation des nombres, les mots et expressions standard, les indicatifs d'appel, les fréquences (sol, tour, approche, information), le collationnement, l'échelle de lisibilité, des exemples d'échanges au départ et à l'arrivée de Maya-Maya, puis les procédures de détresse (MAYDAY), d'urgence (PAN PAN) et de panne radio.",
          None),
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
        "COMMUNICATIONS" => "Communications",
        _ => m,
    }
}

/// Leçon à ouvrir en entrant dans la Formation (posée par le tableau de bord) :
/// (code de la leçon, démarrer directement le quiz ?).
#[derive(Resource, Default)]
pub(crate) struct OpenLesson(pub Option<(String, bool)>);

/// Leçon à présenter en salle de cours (code), posée en entrant dans `Cours`.
#[derive(Resource, Default)]
pub(crate) struct CoursOuvert(pub Option<String>);

/// Nombre de questions du quiz d'une leçon (0 = pas de quiz).
pub(crate) fn quiz_len(code: &str) -> usize {
    quiz_for(code).len()
}
pub(crate) const CONTROLS_HELP: &str = "COMMANDES DE VOL\n\
↑ / ↓ tangage   ·   ← / → roulis   ·   Q / E palonnier   ·   Z / X gaz\n\
F volets   ·   G train   ·   Espace frein de parking   ·   C / V vue cockpit / extérieure\n\
[ / ] trim   ·   , / . calage QNH   ·   R plein (payant, au sol)   ·   T robinet carburant   ·   P infos du lieu   ·   B vue satellite   ·   L phares   ·   K panne moteur\n\
I conditions givrantes   ·   H dégivrer   ·   M master (BAT + ALT)   ·   Échap pause\n\
TABLEAU (ou clic gauche en vue cockpit)   ·   1 / 2 clé de magnétos (2 maintenu = démarreur)   ·   3 / 4 mixture\n\
5 BAT   ·   6 ALT   ·   7 avionique   ·   8 pompe   ·   U coupe-carburant   ·   F5 anticollision   ·   F6 navigation   ·   F7 strobes   ·   F8 roulage   ·   F9 Pitot\n\
J recaler le conservateur de cap sur le compas   ·   N panne de dépression (gyroscopes)\n\
VUE COCKPIT   ·   clic droit + souris regarder   ·   molette zoom   ·   Y carte mobile (GPS)   ·   O se pencher vers le tableau   ·   clic molette regard droit devant\n\
; / ' OBS NAV 2   ·   - / = repère de cap   ·   9 / 0 rose ADF\n\
Manette : sticks, gâchettes (gaz) et Start (pause).   ·   F3 : images par seconde\n\
Touches et manette modifiables dans %APPDATA%\\academie-pilotage\\controls.toml (valeurs par défaut ci-dessus).";
