//! Carrière du pilote : boucle de jeu « tableau de bord ► activité ► récompense ».
//!
//! Ce module ajoute par-dessus le vol libre (voir `pages.rs`) :
//!   - une **progression** locale (XP, crédits, licence, missions réussies),
//!     enregistrée sur le disque pour survivre aux redémarrages (hors ligne) ;
//!   - un **tableau de bord** (hub) avec menu burger à gauche et profil à droite
//!     (remplace l'ancien menu principal) ;
//!   - des **vols encadrés** (missions) : une liste d'objectifs suivis en temps
//!     réel pendant le vol (décoller, monter, atteindre une vitesse, se poser) ;
//!   - un **débriefing** après l'atterrissage : une note sur 100, une mention,
//!     et des récompenses (XP + crédits) ajoutées à la carrière.
//!
//! La progression de carrière (XP/crédits/missions) est pour l'instant **locale**
//! au poste de jeu ; le cursus théorique et le carnet de vol, eux, restent
//! synchronisés avec le backend (voir `net.rs`). Fusionner les deux (carrière
//! côté serveur) est une étape ultérieure.

use std::fs;
use std::path::PathBuf;

use bevy::app::AppExit;
use bevy::prelude::*;
use fdm::{Aircraft, Simulation};
use serde::{Deserialize, Serialize};

use crate::net;
use crate::pages::{
    self, body_text, enter_pressed, menu_items, set_body, spawn_page, AppState, MenuCursor,
    PageBody, UiFonts, ACCENT, BG, BORDER, CARD, MUTED, TEXT,
};

const M_TO_FT: f32 = 3.280_84;
const MS_TO_KT: f32 = 1.943_84;
const MS_TO_FPM: f32 = 196.850_4;

/// Palier d'XP entre deux niveaux.
const XP_PER_LEVEL: u32 = 500;

// ===========================================================================
// Progression du pilote (persistée localement).
// ===========================================================================
#[derive(Resource, Serialize, Deserialize, Clone)]
pub struct Career {
    /// XP cumulée (détermine le niveau et la licence).
    pub xp: u32,
    /// Crédits du pilote (monnaie du jeu).
    pub credits: u32,
    /// Identifiants des missions déjà réussies (note ≥ 70).
    pub completed: Vec<String>,
}

impl Default for Career {
    fn default() -> Self {
        // Petit pécule de départ pour amorcer la carrière.
        Self { xp: 0, credits: 150, completed: Vec::new() }
    }
}

impl Career {
    pub fn level(&self) -> u32 {
        1 + self.xp / XP_PER_LEVEL
    }

    /// XP acquise à l'intérieur du niveau courant et XP nécessaire au niveau.
    fn level_progress(&self) -> (u32, u32) {
        (self.xp % XP_PER_LEVEL, XP_PER_LEVEL)
    }

    pub fn licence(&self) -> &'static str {
        match self.xp {
            0..=399 => "Élève pilote",
            400..=1499 => "LAPL (en cours)",
            1500..=3999 => "PPL (en cours)",
            _ => "PPL",
        }
    }

    fn load() -> Self {
        fs::read_to_string(save_file())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save(&self) {
        let dir = data_dir();
        let _ = fs::create_dir_all(&dir);
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = fs::write(save_file(), s);
        }
    }
}

fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("academie-pilotage")
}

fn save_file() -> PathBuf {
    data_dir().join("career.json")
}

// ===========================================================================
// Missions (vols encadrés) : objectifs suivis en vol.
// ===========================================================================
#[derive(Clone, Copy)]
enum ObjKind {
    /// Quitter le sol (décoller).
    Takeoff,
    /// Atteindre une altitude (ft).
    Altitude(f32),
    /// Atteindre une vitesse-air (kt).
    Speed(f32),
    /// Tenir un cap (° ± tolérance) en vol.
    Heading(f32, f32),
    /// Se poser avec un taux de chute sous le seuil (ft/min). Déclenche la fin.
    Land(f32),
}

#[derive(Clone)]
struct Objective {
    label: String,
    kind: ObjKind,
}

#[derive(Clone)]
struct Mission {
    id: String,
    title: String,
    aircraft_code: String,
    aircraft_label: String,
    brief: String,
    /// Cours théorique recommandé avant la mission.
    theory: String,
    objectives: Vec<Objective>,
    reward_xp: u32,
    reward_credits: u32,
}

fn obj(label: &str, kind: ObjKind) -> Objective {
    Objective { label: label.to_string(), kind }
}

/// Catalogue des vols encadrés. Progression pensée du plus simple au plus exigeant.
fn missions() -> Vec<Mission> {
    vec![
        Mission {
            id: "circuit".into(),
            title: "Premier tour de piste".into(),
            aircraft_code: "C172".into(),
            aircraft_label: "Cessna 172 Skyhawk".into(),
            brief: "Décolle, monte en palier, fais le tour et repose-toi en douceur. \
                    Le b.a.-ba du pilote : gérer la montée, la vitesse et surtout l'arrondi \
                    au poser."
                .into(),
            theory: "Portance et décrochage".into(),
            objectives: vec![
                obj("Décoller", ObjKind::Takeoff),
                obj("Monter à 1000 ft", ObjKind::Altitude(1000.0)),
                obj("Atteindre 80 kt", ObjKind::Speed(80.0)),
                obj("Se poser en douceur (< 400 ft/min)", ObjKind::Land(400.0)),
            ],
            reward_xp: 300,
            reward_credits: 200,
        },
        Mission {
            id: "montee".into(),
            title: "Montée, cap et palier".into(),
            aircraft_code: "C172".into(),
            aircraft_label: "Cessna 172 Skyhawk".into(),
            brief: "Monte franchement, tiens un cap nord et stabilise la vitesse de croisière \
                    avant de revenir te poser. On travaille la tenue de cap et la gestion de la montée."
                .into(),
            theory: "Vent, QNH et vitesse-air".into(),
            objectives: vec![
                obj("Décoller", ObjKind::Takeoff),
                obj("Monter à 2500 ft", ObjKind::Altitude(2500.0)),
                obj("Atteindre 95 kt", ObjKind::Speed(95.0)),
                obj("Tenir le cap nord (360° ± 25°)", ObjKind::Heading(360.0, 25.0)),
                obj("Se poser (< 450 ft/min)", ObjKind::Land(450.0)),
            ],
            reward_xp: 420,
            reward_credits: 260,
        },
        Mission {
            id: "approche".into(),
            title: "Approche de précision".into(),
            aircraft_code: "C172".into(),
            aircraft_label: "Cessna 172 Skyhawk".into(),
            brief: "Un tour plus court, mais le poser doit être propre : vise un arrondi tout \
                    en finesse, moteur réduit, pour toucher les roues le plus doucement possible."
                .into(),
            theory: "Approche ILS".into(),
            objectives: vec![
                obj("Décoller", ObjKind::Takeoff),
                obj("Monter à 1500 ft", ObjKind::Altitude(1500.0)),
                obj("Atteindre 90 kt", ObjKind::Speed(90.0)),
                obj("Poser de précision (< 300 ft/min)", ObjKind::Land(300.0)),
            ],
            reward_xp: 540,
            reward_credits: 320,
        },
    ]
}

/// État du vol encadré en cours (et résultat une fois posé).
#[derive(Resource, Default)]
struct ActiveMission {
    /// Index dans `missions()` ; `None` = aucune mission.
    idx: Option<usize>,
    /// Vrai pendant le vol de mission (du décollage au débriefing).
    active: bool,
    /// Objectif accompli ? (même indexation que `mission.objectives`).
    done: Vec<bool>,
    /// Temps écoulé en vol depuis le décollage (s).
    air_secs: f32,
    prev_ground: bool,
    stalled_ever: bool,
    // --- Résultat (rempli à l'atterrissage, lu par le débriefing). ---
    finished: bool,
    sink_fpm: f32,
    note: u32,
    mention: String,
    gained_xp: u32,
    gained_credits: u32,
    first_time: bool,
}

/// Curseur de la liste des missions.
#[derive(Resource, Default)]
struct MissionCursor(usize);

// ===========================================================================
// Plugin.
// ===========================================================================
pub struct CareerPlugin;

impl Plugin for CareerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Career::load())
            .init_resource::<ActiveMission>()
            .init_resource::<MissionCursor>()
            // Tableau de bord (hub).
            .add_systems(OnEnter(AppState::MainMenu), enter_dashboard)
            .add_systems(
                Update,
                (dashboard_input, update_dashboard).chain().run_if(in_state(AppState::MainMenu)),
            )
            // Vol encadré : briefing.
            .add_systems(OnEnter(AppState::Mission), enter_mission)
            .add_systems(
                Update,
                (mission_input, update_mission_page).chain().run_if(in_state(AppState::Mission)),
            )
            // Suivi des objectifs + panneau pendant le vol.
            .add_systems(OnEnter(AppState::Flight), setup_mission_hud)
            .add_systems(
                Update,
                (track_mission, update_mission_hud).chain().run_if(in_state(AppState::Flight)),
            )
            // Débriefing.
            .add_systems(OnEnter(AppState::Debrief), enter_debrief)
            .add_systems(
                Update,
                (debrief_input, update_debrief).chain().run_if(in_state(AppState::Debrief)),
            );
    }
}

// ===========================================================================
// Tableau de bord (hub) : menu burger + profil.
// ===========================================================================
const ACTIVITIES: [&str; 6] = [
    "Vol encadré",
    "Cours théoriques",
    "Vol libre",
    "Carnet de vol",
    "Options",
    "Quitter",
];
const ACT_DESC: [&str; 6] = [
    "Missions guidées avec objectifs et note. Gagne de l'XP et des crédits.",
    "Salle de classe : cours puis quiz de validation du cursus.",
    "Choisir librement un avion et un scénario, puis décoller.",
    "Tes vols enregistrés et ton avancement dans le cursus.",
    "Son, compte élève et rappel des commandes.",
    "Fermer le simulateur.",
];

#[derive(Component)]
struct DashProfile;

fn enter_dashboard(mut commands: Commands, fonts: Res<UiFonts>, mut cursor: ResMut<MenuCursor>) {
    cursor.index = 0;
    let ui = fonts.ui.clone();
    let font = |size: f32| TextFont { font: ui.clone(), font_size: size, ..default() };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(BG),
            StateScoped(AppState::MainMenu),
        ))
        .with_children(|root| {
            root.spawn((Text::new("ACADÉMIE DE PILOTAGE"), font(15.0), TextColor(ACCENT)));
            root.spawn((Text::new("Tableau de bord"), font(36.0), TextColor(TEXT)));

            // Deux colonnes : menu burger (gauche) + profil (droite).
            root.spawn(Node {
                width: Val::Px(960.0),
                column_gap: Val::Px(20.0),
                ..default()
            })
            .with_children(|row| {
                // Colonne menu.
                row.spawn((
                    Node {
                        width: Val::Px(360.0),
                        min_height: Val::Px(320.0),
                        padding: UiRect::all(Val::Px(26.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(14.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(CARD),
                    BorderColor(BORDER),
                    BorderRadius::all(Val::Px(14.0)),
                ))
                .with_children(|col| {
                    col.spawn((Text::new("☰   MENU PILOTE"), font(16.0), TextColor(MUTED)));
                    col.spawn(Node { height: Val::Px(4.0), ..default() });
                    menu_items(col, &ui, &ACTIVITIES);
                });

                // Colonne profil.
                row.spawn((
                    Node {
                        flex_grow: 1.0,
                        min_height: Val::Px(320.0),
                        padding: UiRect::all(Val::Px(26.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(10.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(CARD),
                    BorderColor(BORDER),
                    BorderRadius::all(Val::Px(14.0)),
                ))
                .with_children(|col| {
                    col.spawn((Text::new("PROFIL"), font(16.0), TextColor(ACCENT)));
                    col.spawn((Text::new(""), font(18.0), TextColor(TEXT), DashProfile));
                    col.spawn(Node { flex_grow: 1.0, ..default() });
                    col.spawn((Text::new(""), font(15.0), TextColor(MUTED), PageBody));
                });
            });

            root.spawn((
                Text::new("↑ / ↓ : choisir   ·   Entrée : valider"),
                font(14.0),
                TextColor(MUTED),
            ));
        });
}

fn dashboard_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut cursor: ResMut<MenuCursor>,
    mut next: ResMut<NextState<AppState>>,
    mut exit: EventWriter<AppExit>,
) {
    let n = ACTIVITIES.len();
    if keys.just_pressed(KeyCode::ArrowDown) {
        cursor.index = (cursor.index + 1) % n;
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        cursor.index = (cursor.index + n - 1) % n;
    }
    if enter_pressed(&keys) {
        match cursor.index {
            0 => next.set(AppState::Mission),
            1 => next.set(AppState::Formation),
            2 => next.set(AppState::Selection),
            3 => next.set(AppState::Carnet),
            4 => next.set(AppState::Options),
            _ => {
                exit.send(AppExit::Success);
            }
        }
    }
}

fn update_dashboard(
    career: Res<Career>,
    session: Res<net::Session>,
    cursor: Res<MenuCursor>,
    mut profile: Query<&mut Text, (With<DashProfile>, Without<PageBody>)>,
    mut desc: Query<&mut Text, (With<PageBody>, Without<DashProfile>)>,
) {
    let name = if session.is_authed() {
        session.username()
    } else {
        "Invité (progression locale)".to_string()
    };
    let (within, span) = career.level_progress();
    let filled = (within * 20 / span.max(1)) as usize;
    let bar: String = "█".repeat(filled) + &"░".repeat(20 - filled);
    let next_mission = missions()
        .into_iter()
        .find(|m| !career.completed.contains(&m.id))
        .map(|m| m.title)
        .unwrap_or_else(|| "Toutes validées 🎉".to_string());
    let cursus = session.syllabus_pct().map(|p| format!("{p} %")).unwrap_or_else(|| "—".to_string());

    let s = format!(
        "Pilote : {}\nLicence : {}\n\nNiveau {}\n{}   {} / {} XP\n\nCrédits : {}\nMissions réussies : {}\nCursus théorique : {}\n\nProchaine mission : {}",
        name,
        career.licence(),
        career.level(),
        bar,
        within,
        span,
        career.credits,
        career.completed.len(),
        cursus,
        next_mission,
    );
    for mut t in &mut profile {
        if t.0 != s {
            t.0 = s.clone();
        }
    }

    let d = ACT_DESC[cursor.index.min(ACT_DESC.len() - 1)].to_string();
    for mut t in &mut desc {
        if t.0 != d {
            t.0 = d.clone();
        }
    }
}

// ===========================================================================
// Vol encadré : briefing (choix de la mission).
// ===========================================================================
fn enter_mission(mut commands: Commands, fonts: Res<UiFonts>, mut cursor: ResMut<MissionCursor>) {
    cursor.0 = 0;
    let ui = fonts.ui.clone();
    spawn_page(
        &mut commands,
        &fonts,
        AppState::Mission,
        "Vol encadré",
        "↑ / ↓ : choisir   ·   Entrée : démarrer la mission   ·   Échap : retour",
        |p| body_text(p, &ui, 18.0),
    );
}

#[allow(clippy::too_many_arguments)]
fn mission_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut cursor: ResMut<MissionCursor>,
    mut am: ResMut<ActiveMission>,
    mut sel: ResMut<pages::Selection>,
    mut sim: ResMut<crate::Sim>,
    mut flight: ResMut<crate::FlightInput>,
    mut landing: ResMut<crate::Landing>,
    mut next: ResMut<NextState<AppState>>,
) {
    let list = missions();
    let n = list.len().max(1);
    if keys.just_pressed(KeyCode::Escape) {
        next.set(AppState::MainMenu);
        return;
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        cursor.0 = (cursor.0 + 1) % n;
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        cursor.0 = (cursor.0 + n - 1) % n;
    }
    if enter_pressed(&keys) {
        let idx = cursor.0.min(list.len().saturating_sub(1));
        let Some(m) = list.get(idx) else { return };

        // Arme la mission : objectifs remis à zéro, chrono prêt.
        *am = ActiveMission {
            idx: Some(idx),
            active: true,
            done: vec![false; m.objectives.len()],
            prev_ground: true,
            ..Default::default()
        };

        // Renseigne la sélection (utilisée par le HUD et le carnet de vol).
        sel.chosen_aircraft = m.aircraft_label.clone();
        sel.chosen_aircraft_code = m.aircraft_code.clone();
        sel.chosen_scenario = format!("Mission : {}", m.title);

        // Nouveau vol propre, au sol.
        sim.0 = Simulation::new(Aircraft::from_code(&m.aircraft_code), fdm::State::on_ground())
            .with_weather(crate::default_weather());
        *flight = crate::FlightInput::default();
        *landing = crate::Landing::default();
        next.set(AppState::Flight);
    }
}

fn update_mission_page(
    cursor: Res<MissionCursor>,
    career: Res<Career>,
    mut q: Query<&mut Text, With<PageBody>>,
) {
    let list = missions();
    let idx = cursor.0.min(list.len().saturating_sub(1));

    let mut s = String::from("MISSIONS\n");
    for (i, m) in list.iter().enumerate() {
        let mark = if career.completed.contains(&m.id) { " ✔" } else { "" };
        if i == idx {
            s.push_str(&format!("▶   {}{}\n", m.title, mark));
        } else {
            s.push_str(&format!("      {}{}\n", m.title, mark));
        }
    }

    if let Some(m) = list.get(idx) {
        s.push_str(&format!("\n{}\n{}\n\n", m.title.to_uppercase(), m.aircraft_label));
        s.push_str(&m.brief);
        s.push_str("\n\nOBJECTIFS\n");
        for o in &m.objectives {
            s.push_str(&format!("   ○  {}\n", o.label));
        }
        s.push_str(&format!(
            "\nRécompense : {} XP   ·   {} crédits\nCours conseillé : « {} »",
            m.reward_xp, m.reward_credits, m.theory
        ));
        if career.completed.contains(&m.id) {
            s.push_str("\n\nDéjà validée — tu peux la refaire (récompense réduite).");
        }
    }
    set_body(&mut q, s);
}

// ===========================================================================
// Suivi des objectifs pendant le vol + panneau en haut à droite.
// ===========================================================================
#[derive(Component)]
struct MissionHud;

fn setup_mission_hud(mut commands: Commands, fonts: Res<UiFonts>) {
    let ui = fonts.ui.clone();
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                right: Val::Px(12.0),
                padding: UiRect::all(Val::Px(12.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.62)),
            BorderColor(BORDER),
            BorderRadius::all(Val::Px(10.0)),
            StateScoped(AppState::Flight),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new(""),
                TextFont { font: ui.clone(), font_size: 15.0, ..default() },
                TextColor(TEXT),
                MissionHud,
            ));
        });
}

/// Différence angulaire minimale entre deux caps (0..180°).
fn heading_diff(a: f32, b: f32) -> f32 {
    let d = (a - b).abs() % 360.0;
    if d > 180.0 {
        360.0 - d
    } else {
        d
    }
}

fn track_mission(
    sim: Res<crate::Sim>,
    time: Res<Time>,
    mut am: ResMut<ActiveMission>,
    mut career: ResMut<Career>,
    mut next: ResMut<NextState<AppState>>,
) {
    if !am.active || am.finished || am.idx.is_none() {
        return;
    }
    let m = missions()[am.idx.unwrap()].clone();

    let on_ground = sim.0.telemetry.on_ground;
    let alt_ft = sim.0.indicated_altitude() * M_TO_FT;
    let spd_kt = sim.0.telemetry.airspeed * MS_TO_KT;
    let hdg = sim.0.state.heading_deg();
    if sim.0.telemetry.stalled {
        am.stalled_ever = true;
    }
    if !on_ground {
        am.air_secs += time.delta_secs();
    }

    // Objectifs à accomplissement « verrouillé » (une fois atteints, acquis).
    for (i, o) in m.objectives.iter().enumerate() {
        if am.done[i] {
            continue;
        }
        let reached = match o.kind {
            ObjKind::Takeoff => !on_ground && am.air_secs > 1.0,
            ObjKind::Altitude(a) => alt_ft >= a,
            ObjKind::Speed(s) => spd_kt >= s,
            ObjKind::Heading(h, tol) => !on_ground && heading_diff(hdg, h) <= tol,
            ObjKind::Land(_) => false, // évalué au toucher des roues
        };
        if reached {
            am.done[i] = true;
        }
    }

    // Toucher des roues après un vrai vol → débriefing.
    if on_ground && !am.prev_ground && am.air_secs > 8.0 {
        let sink = (-sim.0.state.vertical_speed() * MS_TO_FPM).max(0.0);
        finalize_mission(&mut am, &mut career, &m, sink);
        next.set(AppState::Debrief);
    }
    am.prev_ground = on_ground;
}

fn update_mission_hud(am: Res<ActiveMission>, mut q: Query<&mut Text, With<MissionHud>>) {
    let s = if am.active && !am.finished {
        if let Some(idx) = am.idx {
            let m = missions()[idx].clone();
            let mut s = format!("MISSION\n{}\n\n", m.title);
            for (i, o) in m.objectives.iter().enumerate() {
                let box_ = if am.done.get(i).copied().unwrap_or(false) { "✔" } else { "○" };
                s.push_str(&format!("{}  {}\n", box_, o.label));
            }
            s
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    for mut t in &mut q {
        if t.0 != s {
            t.0 = s.clone();
        }
    }
}

/// Calcule la note, la mention et les récompenses, et les applique à la carrière.
fn finalize_mission(am: &mut ActiveMission, career: &mut Career, m: &Mission, sink: f32) {
    let mut got = 0u32;
    let mut max = 0u32;
    for (i, o) in m.objectives.iter().enumerate() {
        let (g, mx) = match o.kind {
            ObjKind::Takeoff => (if am.done[i] { 15 } else { 0 }, 15),
            ObjKind::Altitude(_) => (if am.done[i] { 25 } else { 0 }, 25),
            ObjKind::Speed(_) => (if am.done[i] { 15 } else { 0 }, 15),
            ObjKind::Heading(_, _) => (if am.done[i] { 15 } else { 0 }, 15),
            ObjKind::Land(target) => {
                am.done[i] = sink <= target;
                // Qualité du poser (indépendante du seuil de la mission).
                let lp = if sink < 150.0 {
                    35
                } else if sink < 300.0 {
                    28
                } else if sink < 500.0 {
                    16
                } else {
                    6
                };
                (lp, 35)
            }
        };
        got += g;
        max += mx;
    }
    let mut note = (got * 100 / max.max(1)).min(100);
    if am.stalled_ever {
        note = note.saturating_sub(10);
    }

    let mention = if note >= 85 {
        "Excellent"
    } else if note >= 70 {
        "Bien — mission validée"
    } else if note >= 50 {
        "Passable"
    } else {
        "À refaire"
    };

    let first = note >= 70 && !career.completed.contains(&m.id);
    let gained_xp = (m.reward_xp * note / 100).max(10);
    let base_credits = if first { m.reward_credits } else { m.reward_credits / 5 };
    let gained_credits = base_credits * note / 100;

    career.xp += gained_xp;
    career.credits += gained_credits;
    if note >= 70 && !career.completed.contains(&m.id) {
        career.completed.push(m.id.clone());
    }
    career.save();

    am.finished = true;
    am.sink_fpm = sink;
    am.note = note;
    am.mention = mention.to_string();
    am.gained_xp = gained_xp;
    am.gained_credits = gained_credits;
    am.first_time = first;
}

// ===========================================================================
// Débriefing : note + récompenses.
// ===========================================================================
fn enter_debrief(mut commands: Commands, fonts: Res<UiFonts>) {
    let ui = fonts.ui.clone();
    spawn_page(
        &mut commands,
        &fonts,
        AppState::Debrief,
        "Débriefing",
        "Entrée : retour au tableau de bord",
        |p| body_text(p, &ui, 19.0),
    );
}

fn debrief_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut am: ResMut<ActiveMission>,
    mut next: ResMut<NextState<AppState>>,
) {
    if enter_pressed(&keys) || keys.just_pressed(KeyCode::Escape) {
        am.active = false;
        next.set(AppState::MainMenu);
    }
}

fn update_debrief(am: Res<ActiveMission>, career: Res<Career>, mut q: Query<&mut Text, With<PageBody>>) {
    let Some(idx) = am.idx else {
        set_body(&mut q, "Aucune mission.".to_string());
        return;
    };
    let m = missions()[idx].clone();

    let mut s = format!("{}\n\nNOTE : {} / 100   —   {}\n\n", m.title.to_uppercase(), am.note, am.mention);

    s.push_str("OBJECTIFS\n");
    for (i, o) in m.objectives.iter().enumerate() {
        let ok = am.done.get(i).copied().unwrap_or(false);
        s.push_str(&format!("   {}  {}\n", if ok { "✔" } else { "✗" }, o.label));
    }

    let quality = if am.sink_fpm < 150.0 {
        "en douceur"
    } else if am.sink_fpm < 300.0 {
        "correct"
    } else if am.sink_fpm < 500.0 {
        "ferme"
    } else {
        "brutal"
    };
    s.push_str(&format!("\nPoser : {:.0} ft/min ({})\n", am.sink_fpm, quality));
    if am.stalled_ever {
        s.push_str("Décrochage détecté en vol : −10 points.\n");
    }

    s.push_str(&format!(
        "\nRÉCOMPENSES\n   + {} XP\n   + {} crédits{}\n",
        am.gained_xp,
        am.gained_credits,
        if am.first_time { "   (1re réussite !)" } else { "" }
    ));
    s.push_str(&format!(
        "\nTotaux : niveau {}   ·   {} XP   ·   {} crédits   ·   {}",
        career.level(),
        career.xp,
        career.credits,
        career.licence(),
    ));
    set_body(&mut q, s);
}
