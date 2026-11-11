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

use bevy::prelude::*;
use fdm::Simulation;
use serde::{Deserialize, Serialize};

use crate::pages::{self, body_text, enter_pressed, set_body, spawn_page, AppState, PageBody, UiFonts, BORDER, TEXT};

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
    /// XP gagnée par jour (jour = nombre de jours depuis le 1er janv. 1970),
    /// pour le graphe « Logtime · XP » du tableau de bord.
    #[serde(default)]
    pub xp_log: Vec<(i64, u32)>,
    /// Temps de vol cumulé (minutes).
    #[serde(default)]
    pub flight_minutes: f64,
    /// Nombre de vols effectués (décollage → atterrissage).
    #[serde(default)]
    pub flights: u32,
    /// Jours des atterrissages récents (pour la règle de récence : 3 atterrissages
    /// dans les 90 derniers jours pour emmener des passagers).
    #[serde(default)]
    pub landing_days: Vec<i64>,
    /// Meilleur score (0..100) obtenu à chaque quiz, par code de leçon.
    #[serde(default)]
    pub quiz_best: Vec<(String, u32)>,
    /// Vols planifiés (carte « Prochains vols » du tableau de bord).
    #[serde(default)]
    pub planned: Vec<PlannedFlight>,
}

impl Default for Career {
    fn default() -> Self {
        // On démarre à zéro : niveau 0, 0 crédit, aucun vol.
        Self {
            xp: 0,
            credits: 0,
            completed: Vec::new(),
            xp_log: Vec::new(),
            flight_minutes: 0.0,
            flights: 0,
            landing_days: Vec::new(),
            quiz_best: Vec::new(),
            planned: Vec::new(),
        }
    }
}

/// Un vol planifié : une mission encadrée ou un vol libre, à un jour et une heure.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct PlannedFlight {
    /// Jour (depuis le 1er janv. 1970) et heure de départ (0..24).
    pub day: i64,
    pub hour: u32,
    pub kind: FlightKind,
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub enum FlightKind {
    /// Mission encadrée (identifiant du catalogue).
    Mission(String),
    /// Vol libre : avion (code + libellé) et scénario.
    Free { aircraft_code: String, aircraft_label: String, scenario: String },
}

impl PlannedFlight {
    /// Titre affiché (« Mission : … » ou le scénario).
    pub fn title(&self) -> String {
        match &self.kind {
            FlightKind::Mission(id) => missions()
                .into_iter()
                .find(|m| &m.id == id)
                .map(|m| m.title)
                .unwrap_or_else(|| id.clone()),
            FlightKind::Free { scenario, .. } => format!("Vol libre · {scenario}"),
        }
    }

    /// Avion utilisé.
    pub fn aircraft(&self) -> String {
        match &self.kind {
            FlightKind::Mission(id) => missions()
                .into_iter()
                .find(|m| &m.id == id)
                .map(|m| m.aircraft_label)
                .unwrap_or_default(),
            FlightKind::Free { aircraft_label, .. } => aircraft_label.clone(),
        }
    }

    pub fn is_mission(&self) -> bool {
        matches!(self.kind, FlightKind::Mission(_))
    }
}

/// Demande de départ en vol (posée par le tableau de bord ou le planificateur,
/// exécutée par `launch_requested_flight`).
#[derive(Resource, Default)]
pub struct LaunchRequest(pub Option<PlannedFlight>);

impl Career {
    /// Niveau entier (0 au départ, +1 tous les `XP_PER_LEVEL`).
    pub fn level(&self) -> u32 {
        self.xp / XP_PER_LEVEL
    }

    /// Avancement dans le niveau courant, en pourcentage (0..100).
    pub fn level_pct(&self) -> u32 {
        (self.xp % XP_PER_LEVEL) * 100 / XP_PER_LEVEL
    }

    /// Note un vol terminé (appelé au toucher des roues) et l'enregistre.
    pub fn log_flight(&mut self, minutes: f64) {
        let today = today_epoch_day();
        self.flight_minutes += minutes;
        self.flights += 1;
        self.landing_days.push(today);
        self.landing_days.retain(|d| today - d < 90);
        self.save();
    }

    /// Atterrissages des 90 derniers jours (récence).
    pub fn recent_landings(&self) -> usize {
        let today = today_epoch_day();
        self.landing_days.iter().filter(|d| today - **d < 90).count()
    }

    /// Ids des missions réussies parmi `ids` (pour le radar des compétences).
    pub fn has_completed(&self, id: &str) -> bool {
        self.completed.iter().any(|c| c == id)
    }

    /// Nombre total de missions du catalogue.
    pub fn mission_total(&self) -> usize {
        missions().len()
    }

    /// Enregistre le résultat d'un quiz (on garde le meilleur score).
    pub fn record_quiz(&mut self, lesson: &str, score: u32) {
        match self.quiz_best.iter_mut().find(|(c, _)| c == lesson) {
            Some((_, best)) => *best = (*best).max(score),
            None => self.quiz_best.push((lesson.to_string(), score)),
        }
        self.save();
    }

    /// Meilleur score obtenu à ce quiz, s'il a été passé.
    pub fn quiz_score(&self, lesson: &str) -> Option<u32> {
        self.quiz_best.iter().find(|(c, _)| c == lesson).map(|(_, s)| *s)
    }

    /// Quiz réussi (70 % ou plus) ?
    pub fn quiz_passed(&self, lesson: &str) -> bool {
        self.quiz_score(lesson).is_some_and(|s| s >= 70)
    }

    /// Ajoute un vol planifié (trié par date) et sauvegarde.
    pub fn plan_flight(&mut self, f: PlannedFlight) {
        self.planned.push(f);
        self.planned.sort_by_key(|p| (p.day, p.hour));
        self.save();
    }

    /// Retire un vol planifié et sauvegarde.
    pub fn cancel_flight(&mut self, f: &PlannedFlight) {
        if let Some(i) = self.planned.iter().position(|p| p == f) {
            self.planned.remove(i);
            self.save();
        }
    }

    /// Vols planifiés à venir (aujourd'hui compris), dans l'ordre.
    pub fn upcoming(&self) -> Vec<PlannedFlight> {
        let today = today_epoch_day();
        self.planned.iter().filter(|p| p.day >= today).cloned().collect()
    }

    /// Identifiants et titres des missions (pour la recherche et le planificateur).
    pub fn mission_list(&self) -> Vec<(String, String)> {
        missions().into_iter().map(|m| (m.id, m.title)).collect()
    }

    /// Rang affiché à côté de la sphère verte.
    pub fn rank(&self) -> &'static str {
        match self.level() {
            0..=1 => "Débutant",
            2..=3 => "Cadet",
            4..=6 => "Pilote",
            _ => "Commandant",
        }
    }

    /// Ajoute de l'XP et la note dans le journal du jour.
    fn add_xp(&mut self, amount: u32) {
        self.xp += amount;
        let today = today_epoch_day();
        match self.xp_log.iter_mut().find(|(d, _)| *d == today) {
            Some((_, x)) => *x += amount,
            None => self.xp_log.push((today, amount)),
        }
        // On ne garde que les 60 derniers jours.
        self.xp_log.retain(|(d, _)| today - d < 60);
    }

    /// XP gagnée un jour donné.
    pub fn xp_on(&self, day: i64) -> u32 {
        self.xp_log.iter().filter(|(d, _)| *d == day).map(|(_, x)| *x).sum()
    }

    /// Nombre de missions encore à réussir.
    pub fn pending_missions(&self) -> usize {
        missions().iter().filter(|m| !self.completed.contains(&m.id)).count()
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

pub fn data_dir() -> PathBuf {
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

/// Jour courant (UTC) en nombre de jours depuis le 1er janvier 1970.
pub fn today_epoch_day() -> i64 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    secs.div_euclid(86_400)
}

/// Convertit un jour (depuis 1970) en date civile (année, mois, jour).
/// Algorithme « days_from_civil » inverse de H. Hinnant.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y, m, d)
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
            .init_resource::<LaunchRequest>()
            .add_systems(Update, launch_requested_flight)
            // (Le tableau de bord lui-même est dans `dashboard.rs`.)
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
            )
            // Planification d'un vol.
            .init_resource::<PlannerForm>()
            .add_systems(OnEnter(AppState::Planner), enter_planner)
            .add_systems(
                Update,
                (planner_input, update_planner_page).chain().run_if(in_state(AppState::Planner)),
            );
    }
}

// ===========================================================================
// Dates lisibles (jour depuis 1970 → « jeu. 12 nov. »).
// ===========================================================================
const WEEKDAYS: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];
const MONTHS: [&str; 12] =
    ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];

/// Jour de la semaine (0 = lundi). Le 1er janvier 1970 était un jeudi.
pub fn weekday(day: i64) -> usize {
    (day + 3).rem_euclid(7) as usize
}

/// « jeu. 12 nov. »
pub fn format_day(day: i64) -> String {
    let (_, m, d) = civil_from_days(day);
    format!("{} {} {}", WEEKDAYS[weekday(day)], d, MONTHS[(m - 1) as usize])
}

/// « JEU 12 » (bloc de date des cartes).
pub fn short_day(day: i64) -> String {
    let (_, _, d) = civil_from_days(day);
    format!("{} {}", WEEKDAYS[weekday(day)].trim_end_matches('.').to_uppercase(), d)
}

/// « Aujourd'hui », « Demain » ou la date.
pub fn relative_day(day: i64) -> String {
    match day - today_epoch_day() {
        0 => "Aujourd'hui".to_string(),
        1 => "Demain".to_string(),
        _ => format_day(day),
    }
}

// ===========================================================================
// Planifier un vol : activité (mission ou vol libre), avion, jour, heure.
// ===========================================================================
#[derive(Resource)]
struct PlannerForm {
    /// Ligne sélectionnée : 0 activité, 1 avion, 2 jour, 3 heure.
    row: usize,
    activity: usize,
    aircraft: usize,
    /// Décalage en jours à partir d'aujourd'hui (0..=13).
    day_offset: i64,
    hour: u32,
}

impl Default for PlannerForm {
    fn default() -> Self {
        Self { row: 0, activity: 0, aircraft: 0, day_offset: 1, hour: 9 }
    }
}

/// Activités planifiables : les missions puis les scénarios de vol libre.
fn planner_activities(backend: &crate::net::Backend) -> Vec<(String, Option<String>)> {
    let mut v: Vec<(String, Option<String>)> =
        missions().into_iter().map(|m| (format!("Mission · {}", m.title), Some(m.id))).collect();
    let (_, scenarios, _) = pages::catalog_lists(backend);
    v.extend(scenarios.into_iter().map(|s| (s, None)));
    v
}

fn enter_planner(mut commands: Commands, fonts: Res<UiFonts>, mut form: ResMut<PlannerForm>) {
    form.row = 0;
    let ui = fonts.ui.clone();
    spawn_page(
        &mut commands,
        &fonts,
        AppState::Planner,
        "Planifier un vol",
        "↑ / ↓ : ligne   ·   ← / → : changer   ·   Entrée : planifier   ·   Échap : retour",
        |p| body_text(p, &ui, 19.0),
    );
}

fn planner_input(
    keys: Res<ButtonInput<KeyCode>>,
    backend: Res<crate::net::Backend>,
    mut form: ResMut<PlannerForm>,
    mut career: ResMut<Career>,
    mut next: ResMut<NextState<AppState>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(AppState::MainMenu);
        return;
    }
    let acts = planner_activities(&backend);
    let (aircraft, _, _) = pages::catalog_lists(&backend);
    let is_mission = acts.get(form.activity).is_some_and(|(_, id)| id.is_some());

    if keys.just_pressed(KeyCode::ArrowDown) {
        form.row = (form.row + 1) % 4;
        if form.row == 1 && is_mission {
            form.row = 2; // l'avion est imposé par la mission
        }
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        form.row = (form.row + 3) % 4;
        if form.row == 1 && is_mission {
            form.row = 0;
        }
    }
    let step: i64 = if keys.just_pressed(KeyCode::ArrowRight) {
        1
    } else if keys.just_pressed(KeyCode::ArrowLeft) {
        -1
    } else {
        0
    };
    if step != 0 {
        let wrap = |v: usize, n: usize| ((v as i64 + step).rem_euclid(n.max(1) as i64)) as usize;
        match form.row {
            0 => form.activity = wrap(form.activity, acts.len()),
            1 => form.aircraft = wrap(form.aircraft, aircraft.len()),
            2 => form.day_offset = (form.day_offset + step).clamp(0, 13),
            _ => form.hour = (form.hour as i64 + step).clamp(6, 20) as u32,
        }
    }

    if enter_pressed(&keys) {
        let Some((label, id)) = acts.get(form.activity).cloned() else { return };
        let kind = match id {
            Some(id) => FlightKind::Mission(id),
            None => {
                let (al, ac) = aircraft
                    .get(form.aircraft)
                    .cloned()
                    .unwrap_or_else(|| ("Cessna 172 Skyhawk".to_string(), "C172".to_string()));
                FlightKind::Free { aircraft_code: ac, aircraft_label: al, scenario: label }
            }
        };
        career.plan_flight(PlannedFlight { day: today_epoch_day() + form.day_offset, hour: form.hour, kind });
        next.set(AppState::MainMenu);
    }
}

fn update_planner_page(
    form: Res<PlannerForm>,
    backend: Res<crate::net::Backend>,
    mut q: Query<&mut Text, With<PageBody>>,
) {
    let acts = planner_activities(&backend);
    let (aircraft, _, _) = pages::catalog_lists(&backend);
    let act = acts.get(form.activity);
    let mission = act.and_then(|(_, id)| id.as_ref()).and_then(|id| missions().into_iter().find(|m| &m.id == id));

    let avion = match &mission {
        Some(m) => format!("{}   (imposé par la mission)", m.aircraft_label),
        None => aircraft.get(form.aircraft).map(|(l, c)| format!("{l}   ({c})")).unwrap_or_default(),
    };
    let day = today_epoch_day() + form.day_offset;
    let jour = match form.day_offset {
        0 | 1 => format!("{} · {}", relative_day(day), format_day(day)),
        _ => format_day(day),
    };
    let rows = [
        ("Activité", act.map(|(l, _)| l.clone()).unwrap_or_default()),
        ("Avion", avion),
        ("Jour", jour),
        ("Heure", format!("{:02}:00", form.hour)),
    ];

    let mut s = String::from("NOUVEAU VOL\n\n");
    for (i, (label, value)) in rows.iter().enumerate() {
        let mark = if i == form.row { "▶" } else { "  " };
        s.push_str(&format!("{mark}   {label:<10}   ‹  {value}  ›\n\n"));
    }
    if let Some(m) = &mission {
        s.push_str(&format!("Mission encadrée : {}\nRécompense : {} XP · {} crédits", m.brief, m.reward_xp, m.reward_credits));
    } else {
        s.push_str("Vol libre : aucun objectif imposé, le vol compte dans ton carnet et ta récence.");
    }
    set_body(&mut q, s);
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

fn mission_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut cursor: ResMut<MissionCursor>,
    mut launch: ResMut<LaunchRequest>,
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
        if let Some(m) = list.get(idx) {
            // Départ immédiat, en milieu de matinée.
            launch.0 = Some(PlannedFlight { day: today_epoch_day(), hour: 9, kind: FlightKind::Mission(m.id.clone()) });
        }
    }
}

/// Exécute une demande de départ : arme la mission (ou la désarme pour un vol
/// libre), prépare l'avion au sol, règle l'heure du jeu, puis passe en vol.
/// Un vol planifié lancé est retiré de la liste des prochains vols.
#[allow(clippy::too_many_arguments)]
fn launch_requested_flight(
    mut req: ResMut<LaunchRequest>,
    mut am: ResMut<ActiveMission>,
    mut sel: ResMut<pages::Selection>,
    mut sim: ResMut<crate::Sim>,
    mut flight: ResMut<crate::FlightInput>,
    mut landing: ResMut<crate::Landing>,
    mut clock: ResMut<crate::GameClock>,
    mut career: ResMut<Career>,
    mut next: ResMut<NextState<AppState>>,
) {
    let Some(p) = req.0.take() else { return };
    career.cancel_flight(&p);

    let (code, label) = match &p.kind {
        FlightKind::Mission(id) => {
            let list = missions();
            let Some(idx) = list.iter().position(|m| &m.id == id) else { return };
            let m = &list[idx];
            // Mission armée : objectifs remis à zéro, chrono prêt.
            *am = ActiveMission {
                idx: Some(idx),
                active: true,
                done: vec![false; m.objectives.len()],
                prev_ground: true,
                ..Default::default()
            };
            sel.chosen_scenario = format!("Mission : {}", m.title);
            (m.aircraft_code.clone(), m.aircraft_label.clone())
        }
        FlightKind::Free { aircraft_code, aircraft_label, scenario } => {
            *am = ActiveMission::default();
            sel.chosen_scenario = scenario.clone();
            (aircraft_code.clone(), aircraft_label.clone())
        }
    };
    // Sélection (lue par le HUD et le carnet de vol).
    sel.chosen_aircraft = label;
    sel.chosen_aircraft_code = code.clone();

    // Nouveau vol propre, au sol, à l'heure prévue.
    sim.0 = Simulation::new(crate::fleet::aircraft(&code), fdm::State::on_ground())
        .with_weather(crate::default_weather());
    *flight = crate::FlightInput::default();
    *landing = crate::Landing::default();
    clock.hours = p.hour as f32;
    next.set(AppState::Flight);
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

fn update_mission_hud(
    am: Res<ActiveMission>,
    mut q: Query<(&mut Text, &Parent), With<MissionHud>>,
    mut panels: Query<&mut Node>,
) {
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
    for (mut t, parent) in &mut q {
        if t.0 != s {
            t.0 = s.clone();
        }
        // Pas de mission (vol libre) : le panneau disparaît au lieu de rester vide.
        if let Ok(mut node) = panels.get_mut(parent.get()) {
            let d = if s.is_empty() { Display::None } else { Display::Flex };
            if node.display != d {
                node.display = d;
            }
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

    career.add_xp(gained_xp);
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
