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
        "pil-trajectoires" => vec![
            q("Pour débuter, l'assiette (profondeur) règle surtout :", &["La trajectoire", "La vitesse", "Le cap", "La richesse"], 1),
            q("L'incidence, c'est l'angle entre :", &["Le nez et l'horizon", "L'aile et le vent relatif", "La trajectoire et le sol", "Les ailes et le fuselage"], 1),
            q("Pour monter, on affiche :", &["Puissance réduite et nez bas", "Puissance de montée et assiette à cabrer", "La pleine puissance manche au neutre", "Le ralenti"], 1),
            q("En cas de panne moteur, on vise :", &["La vitesse maximale", "La vitesse de finesse maximale", "La vitesse de décrochage", "La Vne"], 1),
        ],
        "pil-virage" => vec![
            q("Pour faire tourner l'avion, on :", &["Pousse seulement le palonnier", "Incline l'avion", "Réduit la puissance", "Baisse les volets"], 1),
            q("Quand l'inclinaison augmente, le facteur de charge :", &["Diminue", "Ne change pas", "Augmente", "S'annule"], 2),
            q("En virage, la vitesse de décrochage :", &["Diminue", "Augmente", "Ne change pas", "Devient nulle"], 1),
            q("Un virage symétrique se tient avec :", &["La bille au centre", "La bille à gauche", "La bille à droite", "Sans palonnier"], 0),
        ],
        "pil-effets" => vec![
            q("Le lacet inverse se corrige :", &["En poussant le manche", "Au palonnier, du côté du virage", "En réduisant la puissance", "En sortant les volets"], 1),
            q("L'effet dièdre et la dérive rendent l'avion :", &["Instable", "Naturellement stable (il revient seul)", "Plus rapide", "Plus lourd"], 1),
            q("Les effets moteur sont les plus marqués :", &["À haute vitesse, faible puissance", "À basse vitesse, forte puissance", "Moteur coupé", "En descente rapide"], 1),
            q("On corrige les effets moteur :", &["Aux ailerons", "Au palonnier (du pied)", "Au trim", "À la radio"], 1),
        ],
        "pil-decollage" => vec![
            q("Pendant la mise en puissance, on tient l'axe :", &["Aux ailerons", "Au palonnier", "Au trim", "Aux freins"], 1),
            q("La rotation se fait :", &["Dès la mise en puissance", "À la vitesse de rotation Vr", "Après le décollage", "À vitesse maximale"], 1),
            q("La distance de décollage augmente notamment avec :", &["Un vent de face", "Une forte température et l'altitude", "Un avion léger", "Une longue piste"], 1),
            q("Juste après le décollage, la priorité est de :", &["Rentrer les volets tout de suite", "Monter à la vitesse de sécurité", "Virer aussitôt", "Réduire la puissance"], 1),
        ],
        "pil-atterrissage" => vec![
            q("La pente d'approche usuelle est d'environ :", &["1°", "3° (5 %)", "10°", "30°"], 1),
            q("Si le point d'aboutissement « monte » dans le pare-brise, on est :", &["Trop haut", "Trop bas", "Sur le plan", "Trop rapide"], 1),
            q("Par vent de travers, juste avant le poser, on :", &["Garde le crabe", "Décrabe pour aligner l'avion", "Augmente la puissance", "Sort l'aérofrein"], 1),
            q("Une approche non stabilisée impose :", &["De forcer l'atterrissage", "Une remise de gaz", "De couper le moteur", "D'accélérer fort"], 1),
            q("Pendant l'arrondi, l'effet de sol fait que l'avion :", &["Pique au sol", "A tendance à flotter", "Décroche aussitôt", "Accélère"], 1),
        ],
        "pil-aerodrome" => vec![
            q("Sur un aérodrome non contrôlé, on :", &["Reçoit des clairances", "S'auto-informe à la radio", "N'utilise pas la radio", "Ignore les autres"], 1),
            q("Le numéro d'une piste indique :", &["Sa longueur", "Son orientation magnétique", "Son altitude", "Son revêtement"], 1),
            q("Le circuit de piste enchaîne :", &["Montée, croisière, descente", "Vent arrière, étape de base, finale", "Décollage, virage, atterrissage direct", "Roulage, point fixe, décollage"], 1),
            q("Aux PAPI, « deux blancs, deux rouges » signifie :", &["Trop haut", "Trop bas", "Sur le plan", "Hors service"], 2),
            q("La carte qui décrit un terrain est la :", &["Carte VAC", "Carte routière", "Carte météo", "Carte d'état-major"], 0),
        ],
        "pil-espace" => vec![
            q("Le vol à vue (VFR) n'est autorisé qu'en :", &["Toutes conditions", "Conditions VMC", "IMC", "Nuit seulement"], 1),
            q("L'espace aérien est découpé en :", &["Régions horaires", "Classes (A à G)", "Secteurs postaux", "Niveaux de bruit"], 1),
            q("Le service qui sépare les avions et donne des clairances est le :", &["Service d'information", "Service de contrôle", "Service d'alerte", "Service météo"], 1),
            q("Deux avions se rapprochant de face dégagent :", &["Chacun par la droite", "Chacun par la gauche", "Vers le haut", "Vers le bas"], 0),
            q("La prévention des collisions repose d'abord sur :", &["La radio seule", "Voir et éviter", "Le radar", "Le GPS"], 1),
        ],
        "cell-structure" => vec![
            q("Quelle partie de l'avion crée la portance ?", &["Le fuselage", "La voilure (l'aile)", "La dérive", "Le train"], 1),
            q("À quoi sert l'empennage vertical (la dérive) ?", &["Porter l'avion", "Stabiliser en lacet et porter la direction", "Freiner au sol", "Stocker le carburant"], 1),
            q("Le train tricycle se compose de :", &["Une roulette de queue", "Une roue avant et deux roues principales", "Deux roues seulement", "Quatre roues avant"], 1),
            q("Le fuselage sert surtout à :", &["Créer la portance", "Relier l'ensemble et transmettre les efforts", "Produire l'électricité", "Refroidir le moteur"], 1),
        ],
        "cell-commandes" => vec![
            q("La gouverne de profondeur commande :", &["Le roulis", "Le lacet", "Le tangage", "Les volets"], 2),
            q("Les ailerons commandent :", &["Le tangage", "Le roulis", "Le lacet", "La richesse"], 1),
            q("La gouverne de direction se commande :", &["Au manche", "Au palonnier (les pieds)", "À la manette des gaz", "Au trim"], 1),
            q("Les volets sortis, à basse vitesse :", &["Diminuent la portance", "Augmentent la portance (et la traînée)", "Suppriment la traînée", "Coupent le moteur"], 1),
            q("Le compensateur (trim) sert à :", &["Augmenter la puissance", "Annuler l'effort à tenir au manche", "Sortir le train", "Recaler le compas"], 1),
        ],
        "cell-contraintes" => vec![
            q("Le facteur de charge est :", &["La vitesse maximale", "Le rapport portance / poids", "La masse de carburant", "Le régime moteur"], 1),
            q("En vol en palier rectiligne, le facteur de charge vaut :", &["0 g", "1 g", "2 g", "3,8 g"], 1),
            q("En dessous de la vitesse de manœuvre Va :", &["L'avion casse avant de décrocher", "L'avion décroche avant d'atteindre le facteur limite", "Le moteur s'arrête", "L'altimètre se fige"], 1),
            q("Vne est la vitesse :", &["De décrochage", "de manœuvre", "à ne jamais dépasser", "de montée"], 2),
            q("En air turbulent, on adopte plutôt :", &["Vne", "Une vitesse proche de Va", "La vitesse maximale", "La vitesse de décrochage"], 1),
        ],
        "inst-bord" => vec![
            q("L'anémomètre indique la vitesse :", &["Par rapport au sol", "Par rapport à l'air", "Du vent seul", "Verticale"], 1),
            q("Le tube Pitot capte :", &["La pression statique", "La pression totale", "La température", "L'altitude"], 1),
            q("Avec le calage QNH, l'altimètre affiche :", &["Zéro au sol de l'aérodrome", "L'altitude réelle", "La hauteur sol", "Le niveau de vol"], 1),
            q("Le trait rouge de l'anémomètre marque :", &["La vitesse de décrochage", "Vne, à ne jamais dépasser", "La vitesse de croisière", "Le domaine volets"], 1),
            q("« Bille au centre » signifie :", &["Vol symétrique", "Décrochage imminent", "Panne gyroscopique", "Virage maximal"], 0),
            q("Le conservateur de cap, par rapport au compas :", &["Est plus agité", "Est stable mais dérive et se recale sur le compas", "Mesure l'altitude", "Donne la vitesse"], 1),
        ],
        "sys-electrique" => vec![
            q("En vol, le courant est produit surtout par :", &["La batterie", "L'alternateur", "Le compas", "Le Pitot"], 1),
            q("La batterie sert notamment à :", &["Créer la portance", "Lancer le moteur et servir de secours", "Refroidir le moteur", "Mesurer la vitesse"], 1),
            q("Le master (interrupteur général) sert à :", &["Mettre le réseau électrique sous tension", "Sortir les volets", "Purger le carburant", "Régler le trim"], 0),
            q("En cas de panne d'alternateur, on :", &["Augmente tous les consommateurs", "Déleste, garde le vital et se pose", "Coupe le moteur", "Ignore la panne"], 1),
        ],
        "sys-moteur" => vec![
            q("Le temps moteur du cycle quatre temps est :", &["L'admission", "La compression", "La combustion-détente", "L'échappement"], 2),
            q("L'hélice sert à :", &["Refroidir la cabine", "Transformer la puissance en traction", "Produire l'électricité", "Freiner l'avion"], 1),
            q("L'allumage par magnétos a l'avantage d'être :", &["Alimenté par la batterie", "Indépendant de la batterie", "Sans étincelle", "Réservé au sol"], 1),
            q("En montant en altitude, on ajuste la richesse pour :", &["Enrichir le mélange", "Appauvrir le mélange trop riche", "Couper l'essence", "Augmenter l'huile"], 1),
            q("Une baisse progressive de puissance par temps humide évoque :", &["Un givrage carburateur", "Une panne d'alternateur", "Un excès d'huile", "Un décrochage"], 0),
            q("On surveille en permanence :", &["La couleur des ailes", "Régime, pression et température d'huile", "La fréquence radio", "Le calage altimétrique"], 1),
        ],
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
        l("cell-structure", "CELLULE", "La cellule : structure de l'avion",
          "La cellule est la structure de l'avion. La voilure (l'aile) crée la portance et porte l'avion ; le fuselage relie l'ensemble et transmet les efforts ; les empennages horizontal et vertical stabilisent l'avion en tangage et en lacet et portent les gouvernes ; le train d'atterrissage (tricycle ou classique), avec ses freins, son amortissement et ses pneus, supporte l'avion au sol. Le poste de pilotage regroupe les commandes et le tableau de bord.",
          None),
        l("cell-commandes", "CELLULE", "Les commandes de vol",
          "L'avion tourne autour de trois axes passant par le centre de gravité : tangage, roulis et lacet. La gouverne de profondeur commande le tangage (et gère l'incidence, donc la vitesse), les ailerons le roulis, la gouverne de direction le lacet (symétrie). Une gouverne agit en déviant l'air pour créer un moment. Les volets augmentent la portance à basse vitesse au prix de traînée ; le compensateur (trim) annule l'effort au manche ; manche et palonnier se coordonnent pour contrer le lacet inverse.",
          None),
        l("cell-contraintes", "CELLULE", "Les contraintes sur la cellule",
          "Le facteur de charge (n = portance / poids) vaut 1 g en palier et augmente en manœuvre. Chaque avion est certifié dans une catégorie (normale ~+3,8 g, utilitaire, voltige) qui fixe les facteurs limites. Sous le facteur limite la structure reste élastique ; au-delà, déformation permanente puis rupture. Le domaine de vol (diagramme vitesse / facteur de charge) borne l'enveloppe : Vne à ne jamais dépasser, Va sous laquelle l'avion décroche avant de casser. La fatigue des matériaux impose visites et potentiels.",
          None),
        l("aero-portance", "AERODYNAMIQUE", "Comment l'avion vole",
          "Dans l'ordre du Manuel du pilote : l'écoulement de l'air autour du profil, la relation entre vitesse et pression, la naissance de la portance et sa décomposition en portance et traînée, la traînée induite, l'effet de sol et la turbulence de sillage, puis le décrochage (incidence critique) et le lien entre facteur de charge et vitesse de décrochage.",
          Some("FIRST_SOLO")),
        l("inst-bord", "INSTRUMENTS", "Les instruments de bord",
          "Les instruments renseignent sur la vitesse, l'altitude, le cap et l'attitude. Le circuit anémométrique (tube Pitot = pression totale, prise statique = pression au repos) alimente l'anémomètre, qui mesure la vitesse-air (arcs de couleurs : vert normal, blanc volets, jaune prudence, trait rouge Vne). L'altimètre est un baromètre converti en altitude selon son calage (QFE = hauteur, QNH = altitude réelle, 1013 = niveaux de vol). Le variomètre donne la vitesse verticale. Le compas magnétique donne un cap de base. Les gyroscopes (fixité dans l'espace) offrent conservateur de cap, horizon artificiel et indicateur de virage ; la bille indique la symétrie du vol. Les EFIS regroupent le tout sur écrans.",
          None),
        l("pil-trajectoires", "PILOTAGE", "Palier, montée et descente",
          "Les trajectoires dans le plan vertical. On distingue assiette (nez/horizon, visible), incidence (aile/vent relatif, invisible mais source de portance) et trajectoire. À chaque incidence correspond une vitesse : pour débuter, l'assiette (profondeur) règle la vitesse et la puissance règle la trajectoire. Palier (tenir l'altitude), montée (puissance de montée, assiette à cabrer, Vy), descente (puissance réduite, vitesse tenue). Moteur réduit/en panne : vol plané à la vitesse de finesse maximale.",
          None),
        l("pil-virage", "PILOTAGE", "Le virage",
          "Dans le plan horizontal, on tourne en inclinant : une composante de la portance tire vers l'intérieur et courbe la trajectoire. Incliné, la portance verticale diminue, donc on tire un peu (plus d'incidence). Le rayon dépend de la vitesse et de l'inclinaison. Le facteur de charge augmente avec l'inclinaison (~2 g à 60°), donc la vitesse de décrochage monte : un virage serré à basse vitesse est un piège. On garde la bille au centre (vol symétrique).",
          None),
        l("pil-effets", "PILOTAGE", "Effets secondaires et effets moteur",
          "Les gouvernes et le moteur ont des effets secondaires. Lacet inverse : en roulant, l'aile qui monte traîne plus, le nez part à l'opposé — corrigé au palonnier côté virage. Roulis induit par le lacet. L'avion est stable (dérive = girouette, effet dièdre) et revient seul au vol stabilisé. À forte puissance et basse vitesse, les effets moteur (souffle hélicoïdal, couples) font partir le nez de côté — corrigés au pied, surtout au décollage et en montée.",
          None),
        l("pil-decollage", "PILOTAGE", "Le décollage",
          "Enchaînement : alignement dans l'axe, mise en pleine puissance (paramètres dans le vert, axe tenu au palonnier contre les effets moteur), tenue d'axe à l'accélération, rotation à la vitesse Vr (le nez monte, assiette de montée), puis montée initiale à la vitesse de sécurité, axe et bille au centre. La distance de décollage augmente avec la masse, une piste courte/molle/en pente, l'altitude et la température (air peu dense) et le vent arrière : on vérifie les performances avant de partir.",
          None),
        l("pil-atterrissage", "PILOTAGE", "L'approche et l'atterrissage",
          "On suit un plan stable (environ 3°, soit 5 %) vers le point d'aboutissement, à vitesse d'approche tenue. Assiette → vitesse, puissance → plan ; si le point monte on est trop bas (remettre un peu de puissance), s'il descend trop haut (réduire). Par vent de travers, on affiche du crabe puis on décrabe avant le poser. Arrondi en douceur, en tenant compte de l'effet de sol (l'avion flotte). On n'hésite jamais à remettre les gaz ; attention au gradient de vent près du sol.",
          Some("ILS_APPROACH")),
        l("pil-aerodrome", "PILOTAGE", "L'aérodrome et le circuit de piste",
          "Un aérodrome contrôlé délivre des clairances ; un terrain non contrôlé fonctionne à l'auto-information (parfois un AFIS informe). La piste porte un numéro = son orientation magnétique ; le QFU est la piste en service, choisie face au vent. Le circuit de piste (rectangle à hauteur convenue) enchaîne vent arrière, étape de base et finale, le plus souvent par la gauche. On s'intègre en écoutant et en annonçant tôt, à la bonne hauteur. Les PAPI confirment le plan (deux blancs + deux rouges = sur le plan) ; la carte VAC se prépare avant le vol.",
          None),
        l("pil-espace", "PILOTAGE", "L'espace aérien et les règles de l'air",
          "Le VFR (vol à vue) n'est possible qu'en conditions VMC (visibilité et éloignement des nuages). L'espace est découpé en classes (A à G) qui fixent l'admission du VFR, la nécessité d'une clairance et les services rendus. Trois services : contrôle (sépare, donne des clairances), information de vol (renseigne), alerte (déclenche les secours). On respecte des hauteurs minimales de survol (plus hautes au-dessus des villes). La prévention des collisions repose sur « voir et éviter » et des règles de priorité (de face, chacun dégage par la droite).",
          None),
        l("meteo-vent", "METEO", "Vent, QNH et vitesse-air",
          "Les forces dépendent de la vitesse-air (par rapport à l'air), pas de la vitesse sol : un vent debout l'augmente, un vent arrière la diminue. L'altimètre se cale sur une pression (QNH) ; mal calé, il indique une altitude fausse (environ 27 ft par hPa).",
          None),
        l("sys-electrique", "SYSTEMES", "Le circuit électrique",
          "Le circuit électrique produit, stocke et distribue le courant du bord. L'alternateur, entraîné par le moteur, produit en vol et recharge la batterie ; la batterie lance le moteur et sert de réserve de secours (capacité limitée). Les consommateurs (radio, transpondeur, instruments, feux, volets électriques, réchauffage Pitot) tirent sur une barre de distribution (bus) mise sous tension par le master et protégée par des disjoncteurs/fusibles. Un ampèremètre/voltmètre surveille la charge ; en cas de panne d'alternateur, on déleste, on garde le vital et on se pose — le moteur continue grâce à son allumage indépendant.",
          None),
        l("sys-moteur", "SYSTEMES", "Le groupe motopropulseur",
          "Le moteur à pistons travaille en quatre temps (admission, compression, combustion-détente, échappement) et l'hélice (pas fixe ou variable) transforme la puissance en traction. Le circuit carburant (réservoirs, sélecteur, pompe, jauge) alimente le moteur : bon type (souvent AVGAS 100LL), purge de l'eau, suivi de la quantité. L'allumage repose sur deux magnétos indépendantes de la batterie et deux bougies par cylindre. La richesse (mixture) s'ajuste en altitude ; le réchauffage carburateur prévient le givrage. On surveille régime, pression et température d'huile.",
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
        "CELLULE" => "Cellule et commandes",
        "INSTRUMENTS" => "Instruments de bord",
        "PILOTAGE" => "Pilotage de base",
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
