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

use crate::pages::{self, AppState, UiFonts, BORDER, TEXT};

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
    /// Plan de vol déposé (itinéraire, carburant, passagers…) ; absent pour
    /// les vols lancés directement.
    #[serde(default)]
    pub plan: Option<crate::plan_vol::PlanVol>,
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

    /// Enregistre la carrière sur le disque (après un achat, des frais…).
    pub(crate) fn enregistrer(&self) {
        self.save();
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
pub(crate) enum ObjKind {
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
pub(crate) struct Objective {
    pub(crate) label: String,
    pub(crate) kind: ObjKind,
}

#[derive(Clone)]
pub(crate) struct Mission {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) aircraft_code: String,
    pub(crate) aircraft_label: String,
    pub(crate) brief: String,
    /// Cours théorique recommandé avant la mission.
    pub(crate) theory: String,
    pub(crate) objectives: Vec<Objective>,
    pub(crate) reward_xp: u32,
    pub(crate) reward_credits: u32,
}

fn obj(label: &str, kind: ObjKind) -> Objective {
    Objective { label: label.to_string(), kind }
}

/// Catalogue des vols encadrés. Progression pensée du plus simple au plus exigeant.
pub(crate) fn missions() -> Vec<Mission> {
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
                obj("Monter à 2000 ft (≈ 1000 ft sol)", ObjKind::Altitude(2000.0)),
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
            brief: "Monte franchement, tiens l'axe de piste 050° et stabilise la vitesse de croisière \
                    avant de revenir te poser. On travaille la tenue de cap et la gestion de la montée."
                .into(),
            theory: "Vent, QNH et vitesse-air".into(),
            objectives: vec![
                obj("Décoller", ObjKind::Takeoff),
                obj("Monter à 3500 ft (≈ 2500 ft sol)", ObjKind::Altitude(3500.0)),
                obj("Atteindre 95 kt", ObjKind::Speed(95.0)),
                obj("Tenir l'axe de piste 050° (± 25°)", ObjKind::Heading(50.0, 25.0)),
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
                obj("Monter à 2500 ft (≈ 1500 ft sol)", ObjKind::Altitude(2500.0)),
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
pub(crate) struct ActiveMission {
    /// Index dans `missions()` ; `None` = aucune mission.
    pub(crate) idx: Option<usize>,
    /// Vrai pendant le vol de mission (du décollage au débriefing).
    pub(crate) active: bool,
    /// Objectif accompli ? (même indexation que `mission.objectives`).
    pub(crate) done: Vec<bool>,
    /// Temps écoulé en vol depuis le décollage (s).
    pub(crate) air_secs: f32,
    pub(crate) prev_ground: bool,
    pub(crate) stalled_ever: bool,
    // --- Résultat (rempli à l'atterrissage, lu par le débriefing). ---
    pub(crate) finished: bool,
    pub(crate) sink_fpm: f32,
    pub(crate) note: u32,
    pub(crate) mention: String,
    pub(crate) gained_xp: u32,
    pub(crate) gained_credits: u32,
    pub(crate) first_time: bool,
    /// Note par lettre (A à E) et observations de l'instructeur (libellé, nombre).
    pub(crate) lettre: String,
    pub(crate) observations: Vec<(String, u32)>,
    pub(crate) penalite_instructeur: u32,
}

// ===========================================================================
// Plugin.
// ===========================================================================
pub struct CareerPlugin;

impl Plugin for CareerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Career::load())
            .init_resource::<ActiveMission>()
            .init_resource::<LaunchRequest>()
            .add_systems(Update, launch_requested_flight)
            // (Pages Missions, Débriefing, Planifier : voir `screens.rs`.)
            // Suivi des objectifs + panneau pendant le vol.
            .add_systems(OnEnter(AppState::Flight), setup_mission_hud)
            .add_systems(
                Update,
                (track_mission, update_mission_hud).chain().run_if(in_state(AppState::Flight)),
            )
            // En quittant le débriefing, la mission est terminée.
            .add_systems(OnExit(AppState::Debrief), end_mission);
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
    mut prevol: ResMut<crate::prevol::Prevol>,
    mut av: ResMut<crate::instruments::Avionique>,
    mut route: ResMut<crate::plan_vol::RouteActive>,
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
    sim.0 = Simulation::new(crate::fleet::aircraft(&code), crate::aerodrome::runway_start_state())
        .with_weather(crate::default_weather());
    // Plan de vol déposé : carburant embarqué et masse (instructeur à bord en mission).
    if let Some(pv) = &p.plan {
        crate::plan_vol::appliquer(pv, &mut sim.0, p.is_mission());
    }
    // Route à suivre en vol (prochain point tournant affiché).
    *route = p.plan.as_ref().map(crate::plan_vol::RouteActive::depuis).unwrap_or_default();
    *flight = crate::FlightInput::default();
    *landing = crate::Landing::default();
    clock.hours = p.hour as f32;
    // Avant chaque vol : visite prévol, avion froid, autour de l'avion.
    crate::prevol::preparer_visite(&mut prevol, &mut sim.0, &mut flight, &mut av);
    next.set(AppState::Flight);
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
    ins: Res<crate::instructeur::Instructeur>,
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
        finalize_mission(&mut am, &mut career, &m, sink, &ins.observations);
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
fn finalize_mission(
    am: &mut ActiveMission,
    career: &mut Career,
    m: &Mission,
    sink: f32,
    observations: &std::collections::HashMap<crate::instructeur::Correction, u32>,
) {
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
    // Corrections de l'instructeur en vol (§6.3 : sécurité, vitesse, altitude…).
    let penalite = crate::instructeur::penalite(observations);
    note = note.saturating_sub(penalite);

    let (lettre, libelle) = crate::instructeur::lettre(note);
    let mention = if note >= 70 { format!("{libelle} — mission validée") } else { format!("{libelle} — à refaire") };
    let mut obs: Vec<(String, u32)> = observations.iter().map(|(c, n)| (c.observation().to_string(), *n)).collect();
    obs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    am.lettre = lettre.to_string();
    am.observations = obs;
    am.penalite_instructeur = penalite;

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

/// Fin de mission (sortie du débriefing) : plus de suivi d'objectifs.
fn end_mission(mut am: ResMut<ActiveMission>) {
    am.active = false;
}
