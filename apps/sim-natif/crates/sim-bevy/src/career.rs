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
    /// Personnage du joueur (trajet maison ↔ aéroport) : pilote femme, sinon homme.
    #[serde(default)]
    pub pilote_femme: bool,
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
            pilote_femme: false,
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

    /// Choisit le personnage du joueur (homme ou femme) et l'enregistre.
    pub(crate) fn choisir_pilote(&mut self, femme: bool) {
        self.pilote_femme = femme;
        self.save();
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
    // `ACADEMIE_DONNEES=dossier` : sauvegardes ailleurs (essais automatiques :
    // ne jamais écrire dans la vraie carrière du joueur).
    if let Some(d) = std::env::var_os("ACADEMIE_DONNEES") {
        return PathBuf::from(d);
    }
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
// Missions (vols encadrés) : programme de vols liés aux cours théoriques.
// ===========================================================================
/// Exercice demandé en vol. Les objectifs d'une mission s'enchaînent dans
/// l'ordre : seul l'exercice en cours est évalué (l'instructeur l'annonce).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ObjKind {
    /// Quitter le sol (décoller).
    Takeoff,
    /// Atteindre une altitude (ft, altimètre).
    Altitude(f32),
    /// Prendre un cap (° ± tolérance) en vol.
    Heading(f32, f32),
    /// Palier : altitude (ft) ± `tol`, vario sous 300 ft/min, tenu `s` secondes d'affilée.
    Palier { alt: f32, tol: f32, s: f32 },
    /// Montée stabilisée : vitesse (kt) ± `tol` et vario > +300 ft/min, `s` secondes d'affilée.
    Montee { kt: f32, tol: f32, s: f32 },
    /// Descente stabilisée : vitesse ± `tol`, vario entre −300 et −1000 ft/min, `s` secondes.
    Descente { kt: f32, tol: f32, s: f32 },
    /// Virage : inclinaison (°) ± `tol` tenue jusqu'à avoir tourné de `tour` degrés.
    Virage { incl: f32, tol: f32, tour: f32 },
    /// Vol lent : vitesse ± `tol`, altitude tenue à ± 150 ft, `s` secondes d'affilée.
    VolLent { kt: f32, tol: f32, s: f32 },
    /// Décrochage franc puis récupération (vitesse revenue, vario positif) en
    /// perdant moins de `perte` ft. En cas d'échec, l'exercice est à refaire.
    Decrochage { perte: f32 },
    /// Remise de gaz : descendre sous `h` ft sol près du terrain, puis remonter
    /// de 300 ft sans avoir touché la piste.
    RemiseDeGaz { h: f32 },
    /// Plané moteur coupé : vitesse de finesse max ± `tol`, `s` secondes d'affilée.
    Plane { kt: f32, tol: f32, s: f32 },
    /// Survoler un repère (latitude, longitude) à moins de `r` m.
    Survol { lat: f64, lon: f64, r: f32 },
    /// ILS 05 : établi (axe à ± 1°, plan de 3° à ± 0,6°) pendant `s` secondes d'affilée.
    Ils { s: f32 },
    /// Moteur démarré (mise en route depuis l'avion froid).
    MoteurEnMarche,
    /// Clairance(s) radio obtenue(s) : bits de `radio::clairance`.
    Radio(u16),
    /// Rouler jusqu'au point d'arrêt de la piste (au sol, près de la piste).
    PointArret,
    /// S'éloigner du terrain à plus de `m` mètres (sortie de zone).
    Eloignement(f32),
    /// Se poser avec un taux de chute sous le seuil (ft/min). Termine la mission.
    Land(f32),
}

impl ObjKind {
    /// Points de la note (le poser est noté à part, sur 35).
    fn poids(self) -> u32 {
        match self {
            ObjKind::Takeoff | ObjKind::Altitude(_) | ObjKind::Heading(..) => 10,
            ObjKind::MoteurEnMarche | ObjKind::Radio(_) | ObjKind::PointArret | ObjKind::Eloignement(_) => 10,
            ObjKind::Land(_) => 35,
            _ => 20,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Objective {
    pub(crate) label: String,
    pub(crate) kind: ObjKind,
}

#[derive(Clone)]
pub(crate) struct Mission {
    pub(crate) id: String,
    /// Phase du programme (« Maniabilité », « Circuit »…).
    pub(crate) phase: String,
    pub(crate) title: String,
    pub(crate) aircraft_code: String,
    pub(crate) aircraft_label: String,
    pub(crate) brief: String,
    /// Cours théorique principal (titre affiché).
    pub(crate) theory: String,
    /// Leçons à valider avant le vol (codes du programme).
    pub(crate) cours: Vec<String>,
    pub(crate) objectives: Vec<Objective>,
    pub(crate) reward_xp: u32,
    pub(crate) reward_credits: u32,
    /// Vent imposé au sol : provenance (°) et force (kt).
    pub(crate) vent: Option<(f32, f32)>,
    /// Départ en finale 05 au lieu du sol : distance au seuil (m), hauteur (m), vitesse (kt).
    pub(crate) depart_finale: Option<(f32, f32, f32)>,
    /// Panne moteur déclenchée quand cet objectif devient l'exercice en cours.
    pub(crate) panne_a: Option<usize>,
    /// Départ au parking de l'aéroclub (roulage jusqu'à la piste) au lieu
    /// d'être aligné sur la piste.
    pub(crate) depart_parking: bool,
}

fn obj(label: &str, kind: ObjKind) -> Objective {
    Objective { label: label.to_string(), kind }
}

#[allow(clippy::too_many_arguments)]
fn mission(
    id: &str,
    phase: &str,
    title: &str,
    brief: &str,
    theory: &str,
    cours: &[&str],
    objectives: Vec<Objective>,
    reward_xp: u32,
    reward_credits: u32,
) -> Mission {
    Mission {
        id: id.into(),
        phase: phase.into(),
        title: title.into(),
        aircraft_code: "C172".into(),
        aircraft_label: "Diam's PI 01".into(),
        brief: brief.into(),
        theory: theory.into(),
        cours: cours.iter().map(|c| c.to_string()).collect(),
        objectives,
        reward_xp,
        reward_credits,
        vent: None,
        depart_finale: None,
        panne_a: None,
        depart_parking: false,
    }
}

/// Programme des vols encadrés, dans l'ordre de la formation : chaque vol met
/// en pratique les leçons qui le précèdent dans le programme théorique.
/// Altitudes à l'altimètre (QNH) ; Maya-Maya est à 1 048 ft.
pub(crate) fn missions() -> Vec<Mission> {
    use crate::radio::clairance as rc;
    use ObjKind::*;
    let decoller = || obj("Décoller", Takeoff);
    vec![
        // ----- Phase 1 : maniabilité -----------------------------------------
        mission(
            "maniabilite",
            "Maniabilité",
            "Effets des commandes et vol rectiligne",
            "Premier vol avec l'instructeur. Après le décollage, monte à 3 000 ft et découvre l'effet \
             de chaque commande : le manche agit sur l'assiette et l'inclinaison, la manette des gaz sur \
             la puissance. Exercice clé : tenir un palier parfait, ailes à plat, en compensant au trim.",
            "Les commandes de vol",
            &["cell-commandes", "inst-bord"],
            vec![
                decoller(),
                obj("Monter à 3 000 ft", Altitude(3000.0)),
                obj("Palier à 3 000 ft (± 100 ft) pendant 30 s", Palier { alt: 3000.0, tol: 100.0, s: 30.0 }),
                obj("Prendre le cap 050° (± 10°)", Heading(50.0, 10.0)),
                obj("Se poser (< 500 ft/min)", Land(500.0)),
            ],
            250,
            150,
        ),
        mission(
            "montee",
            "Maniabilité",
            "Montée, palier et descente",
            "Les trois trajectoires de base. En montée, puissance pleine et 74 kt (Vy) ; en palier, \
             réduis et compense ; en descente, réduis encore et tiens 80 kt. Chaque changement suit la \
             même règle : puissance, assiette, compensation.",
            "Palier, montée et descente",
            &["pil-trajectoires"],
            vec![
                decoller(),
                obj("Montée stabilisée à 74 kt (± 5 kt) pendant 30 s", Montee { kt: 74.0, tol: 5.0, s: 30.0 }),
                obj("Monter à 3 500 ft", Altitude(3500.0)),
                obj("Palier à 3 500 ft (± 100 ft) pendant 30 s", Palier { alt: 3500.0, tol: 100.0, s: 30.0 }),
                obj("Descente stabilisée à 80 kt (± 8 kt) pendant 30 s", Descente { kt: 80.0, tol: 8.0, s: 30.0 }),
                obj("Se poser (< 450 ft/min)", Land(450.0)),
            ],
            320,
            200,
        ),
        mission(
            "virages",
            "Maniabilité",
            "Virages en palier",
            "Le virage se fait aux ailerons et se coordonne au palonnier ; en palier, il faut tirer un \
             peu sur le manche pour compenser la perte de portance verticale. Fais un tour complet à 30° \
             d'inclinaison, puis un grand virage à 45°.",
            "Le virage",
            &["pil-virage", "pil-effets"],
            vec![
                decoller(),
                obj("Monter à 3 000 ft", Altitude(3000.0)),
                obj("Virage de 360° à 30° d'inclinaison (± 5°)", Virage { incl: 30.0, tol: 5.0, tour: 360.0 }),
                obj("Grand virage de 360° à 45° (± 7°)", Virage { incl: 45.0, tol: 7.0, tour: 360.0 }),
                obj("Revenir en palier à 3 000 ft (± 150 ft) pendant 20 s", Palier { alt: 3000.0, tol: 150.0, s: 20.0 }),
                obj("Se poser (< 450 ft/min)", Land(450.0)),
            ],
            380,
            230,
        ),
        mission(
            "vol-lent",
            "Maniabilité",
            "Vol lent et décrochage",
            "À bonne hauteur (4 000 ft, soit 3 000 ft sol), réduis et vole lentement à 60 kt en tenant \
             l'altitude : les commandes deviennent molles. Puis provoque le décrochage, gaz réduits : \
             l'avion vibre, le nez tombe. Récupère : rends la main, pleine puissance, ailes à plat, sans \
             perdre plus de 300 ft.",
            "Comment l'avion vole",
            &["aero-portance", "pil-trajectoires"],
            vec![
                decoller(),
                obj("Monter à 4 000 ft (sécurité)", Altitude(4000.0)),
                obj("Vol lent à 60 kt (± 5 kt) pendant 30 s", VolLent { kt: 60.0, tol: 5.0, s: 30.0 }),
                obj("Décrocher puis récupérer (perte < 300 ft)", Decrochage { perte: 300.0 }),
                obj("Se poser (< 450 ft/min)", Land(450.0)),
            ],
            420,
            250,
        ),
        // ----- Phase 2 : décollage, circuit, atterrissage --------------------
        mission(
            "decollage",
            "Circuit",
            "Décollage et montée initiale",
            "Aligné sur la 05, pleine puissance, garde l'axe au palonnier. Rotation à 55 kt, puis tiens \
             74 kt dans l'axe de piste ; à 500 ft sol, rentre les volets. Monte jusqu'à l'altitude du \
             circuit (2 000 ft), puis reviens te poser.",
            "Le décollage",
            &["pil-decollage"],
            vec![
                decoller(),
                obj("Tenir l'axe de piste 050° (± 10°)", Heading(50.0, 10.0)),
                obj("Montée initiale à 74 kt (± 5 kt) pendant 30 s", Montee { kt: 74.0, tol: 5.0, s: 30.0 }),
                obj("Monter à 2 000 ft (circuit)", Altitude(2000.0)),
                obj("Se poser (< 450 ft/min)", Land(450.0)),
            ],
            400,
            240,
        ),
        mission(
            "circuit",
            "Circuit",
            "Tour de piste complet",
            "Le tour de piste de Maya-Maya : montée dans l'axe, virage à gauche en vent traversier, \
             vent arrière au cap 230° à 2 000 ft, puis étape de base et finale. Descends stabilisé à \
             70 kt et pose-toi en douceur dans la zone de toucher.",
            "L'aérodrome et le circuit de piste",
            &["pil-atterrissage", "pil-aerodrome"],
            vec![
                decoller(),
                obj("Monter à 2 000 ft (circuit)", Altitude(2000.0)),
                obj("Vent arrière : prendre le cap 230° (± 20°)", Heading(230.0, 20.0)),
                obj("Vent arrière en palier à 2 000 ft (± 100 ft), 20 s", Palier { alt: 2000.0, tol: 100.0, s: 20.0 }),
                obj("Finale stabilisée à 70 kt (± 8 kt) pendant 20 s", Descente { kt: 70.0, tol: 8.0, s: 20.0 }),
                obj("Se poser en douceur (< 350 ft/min)", Land(350.0)),
            ],
            450,
            270,
        ),
        {
            let mut m = mission(
                "vol-tour",
                "Circuit",
                "Vol complet avec la Tour : mise en route, roulage, circuit",
                "Cette fois, tu fais tout comme un vrai pilote. Tu pars du parking de l'aéroclub, avion froid :                  mets en route (master, pompe, mixture, magnétos, démarreur). Appelle le Sol sur 121.9 pour                  demander le roulage (Tab), roule jusqu'au point d'arrêt de la 05, passe sur la Tour 118.7 (F2)                  et annonce-toi prêt au départ. Ne décolle qu'après « autorisé décollage ». En l'air, annonce                  ta vent arrière, puis ta finale, et pose-toi seulement une fois « autorisé atterrissage » reçu.",
                "Radiotéléphonie",
                &["sys-moteur", "comm-radio", "pil-aerodrome"],
                vec![
                    obj("Mettre le moteur en route", MoteurEnMarche),
                    obj("Obtenir le roulage du Sol (121.9)", Radio(rc::ROULAGE)),
                    obj("Rouler jusqu'au point d'arrêt piste 05", PointArret),
                    obj("Obtenir l'autorisation de décoller (Tour 118.7)", Radio(rc::DECOLLAGE)),
                    decoller(),
                    obj("Monter à 2 000 ft (circuit)", Altitude(2000.0)),
                    obj("Annoncer la vent arrière à la Tour", Radio(rc::VENT_ARRIERE)),
                    obj("Obtenir l'autorisation d'atterrir (en finale)", Radio(rc::ATTERRISSAGE)),
                    obj("Se poser (< 400 ft/min)", Land(400.0)),
                ],
                520,
                300,
            );
            m.depart_parking = true;
            m
        },
        mission(
            "remise-gaz",
            "Circuit",
            "Approche interrompue et remise de gaz",
            "Une approche mal engagée se termine toujours par une remise de gaz. Fais un tour de piste, \
             descends en finale sous 200 ft sol, puis remets les gaz : pleine puissance, assiette de \
             montée, volets rentrés par crans. Annonce-le à la tour, refais un circuit et pose-toi.",
            "L'approche et l'atterrissage",
            &["pil-atterrissage", "comm-radio"],
            vec![
                decoller(),
                obj("Monter à 2 000 ft (circuit)", Altitude(2000.0)),
                obj("Remise de gaz sous 200 ft sol, en finale", RemiseDeGaz { h: 200.0 }),
                obj("Remonter à 2 000 ft", Altitude(2000.0)),
                obj("Se poser (< 350 ft/min)", Land(350.0)),
            ],
            480,
            280,
        ),
        // ----- Phase 3 : navigation -------------------------------------------
        mission(
            "nav-ville",
            "Navigation",
            "Navigation à vue au-dessus de Brazzaville",
            "Première navigation : repère-toi à la carte et au paysage. Survole le stade \
             Massamba-Débat, puis le pont du 15-Août sur la Corniche et la basilique Sainte-Anne, avant \
             de revenir à Maya-Maya. Reste côté Brazzaville : l'autre rive du fleuve, c'est Kinshasa, \
             un autre pays et un autre espace aérien.",
            "Naviguer : cheminement et estime",
            &["nav-cartes", "nav-principes", "nav-methodes"],
            vec![
                decoller(),
                obj("Monter à 2 500 ft", Altitude(2500.0)),
                obj("Survoler le stade Massamba-Débat", Survol { lat: -4.2734, lon: 15.24872, r: 700.0 }),
                obj("Survoler le pont du 15-Août (Corniche)", Survol { lat: -4.285433, lon: 15.269197, r: 700.0 }),
                obj("Survoler la basilique Sainte-Anne", Survol { lat: -4.26837, lon: 15.28453, r: 700.0 }),
                obj("Se poser à Maya-Maya (< 450 ft/min)", Land(450.0)),
            ],
            550,
            320,
        ),
        mission(
            "sortie-zone",
            "Navigation",
            "Sortie et retour de zone avec la Tour",
            "Un vrai vol local : tu quittes la zone de Maya-Maya, tu vas te promener, puis tu reviens en              t'annonçant. Demande le départ à la Tour, monte à 2 500 ft, éloigne-toi à plus de 8 km et              annonce ta sortie de zone (Tab). Pour rentrer, rappelle la Tour AVANT d'entrer dans la zone :              position, altitude, intentions. Elle te fera intégrer la vent arrière : annonce-la, puis ta finale.",
            "L'espace aérien",
            &["pil-espace", "comm-radio", "nav-methodes"],
            vec![
                obj("Obtenir l'autorisation de décoller", Radio(rc::DECOLLAGE)),
                decoller(),
                obj("Monter à 2 500 ft", Altitude(2500.0)),
                obj("S'éloigner à plus de 8 km du terrain", Eloignement(8_000.0)),
                obj("Annoncer la sortie de zone", Radio(rc::SORTIE_ZONE)),
                obj("Rappeler la Tour pour rentrer", Radio(rc::RETOUR)),
                obj("Annoncer la vent arrière", Radio(rc::VENT_ARRIERE)),
                obj("Obtenir l'autorisation d'atterrir", Radio(rc::ATTERRISSAGE)),
                obj("Se poser (< 450 ft/min)", Land(450.0)),
            ],
            580,
            340,
        ),
        {
            let mut m = mission(
                "approche",
                "Navigation",
                "Approche ILS piste 05",
                "Tu démarres en finale, à 9 km du seuil, sur l'axe. Garde les deux aiguilles de l'ILS \
                 centrées : le localizer pour l'axe, le glide pour le plan de 3°. Corrige par petites \
                 touches, réduis pour descendre à 500 ft/min et pose-toi avec précision.",
                "Approche ILS",
                &["nav-radio", "proc-ils"],
                vec![
                    obj("Rester établi sur l'ILS pendant 40 s", Ils { s: 40.0 }),
                    obj("Poser de précision (< 300 ft/min)", Land(300.0)),
                ],
                540,
                320,
            );
            m.depart_finale = Some((9000.0, 470.0, 90.0));
            m
        },
        {
            let mut m = mission(
                "vent-travers",
                "Navigation",
                "Atterrissage par vent de travers",
                "Vent du 140° pour 12 kt : plein travers de la piste 05. En finale, l'avion dérive : \
                 crabe pour garder l'axe, puis à l'arrondi décrabe au palonnier et incline légèrement \
                 l'aile au vent. Garde un peu de vitesse en plus.",
                "Vent, QNH et vitesse-air",
                &["meteo-atmosphere", "meteo-vent"],
                vec![
                    decoller(),
                    obj("Monter à 2 000 ft (circuit)", Altitude(2000.0)),
                    obj("Vent arrière : prendre le cap 230° (± 20°)", Heading(230.0, 20.0)),
                    obj("Finale stabilisée à 75 kt (± 8 kt) pendant 20 s", Descente { kt: 75.0, tol: 8.0, s: 20.0 }),
                    obj("Se poser malgré le vent (< 400 ft/min)", Land(400.0)),
                ],
                560,
                330,
            );
            m.vent = Some((140.0, 12.0));
            m
        },
        // ----- Phase 4 : situations anormales et test --------------------------
        mission(
            "performances",
            "Situations anormales",
            "Performances : pente max, vitesse max de montée, croisière",
            "Deux montées à connaître par cœur. À Vx, 62 kt, l'avion monte le plus RAIDE : c'est la vitesse              pour passer un obstacle. À Vy, 74 kt, il monte le plus VITE : c'est la montée normale. Compare              le vario des deux. Puis mets-toi en croisière : palier, puissance réduite, avion compensé.",
            "Les performances",
            &["av-performances", "av-centrage"],
            vec![
                decoller(),
                obj("Montée à Vx 62 kt (± 4 kt) pendant 20 s", Montee { kt: 62.0, tol: 4.0, s: 20.0 }),
                obj("Montée à Vy 74 kt (± 4 kt) pendant 20 s", Montee { kt: 74.0, tol: 4.0, s: 20.0 }),
                obj("Monter à 4 500 ft", Altitude(4500.0)),
                obj("Croisière en palier à 4 500 ft (± 100 ft) pendant 40 s", Palier { alt: 4500.0, tol: 100.0, s: 40.0 }),
                obj("Se poser (< 450 ft/min)", Land(450.0)),
            ],
            600,
            350,
        ),
        {
            let mut m = mission(
                "panne-moteur",
                "Situations anormales",
                "Panne moteur en vol",
                "À 1 500 ft sol, l'instructeur coupe le moteur. Réflexe : tenir la vitesse de meilleure \
                 finesse, 68 kt, choisir un terrain dans le vent, faire la check-list de panne, lancer le MAYDAY (Tab), puis se \
                 poser, sur la piste si elle est à portée, sinon dans un champ dégagé.",
                "Pannes et atterrissages d'urgence",
                &["av-moteur-reduit", "av-urgences"],
                vec![
                    decoller(),
                    obj("Monter à 2 600 ft (≈ 1 500 ft sol)", Altitude(2600.0)),
                    obj("Plané à 68 kt (± 5 kt) pendant 20 s", Plane { kt: 68.0, tol: 5.0, s: 20.0 }),
                    obj("Lancer le MAYDAY à la Tour (Tab)", Radio(rc::MAYDAY)),
                    obj("Atterrissage forcé (< 600 ft/min)", Land(600.0)),
                ],
                650,
                380,
            );
            m.panne_a = Some(2);
            m
        },
        mission(
            "test-en-vol",
            "Situations anormales",
            "Test en vol (vérification de progression)",
            "Le vol de vérification avant le lâcher : l'examinateur enchaîne tout le programme. Montée \
             stabilisée, palier, virage à 30°, vol lent, décrochage, descente et un poser précis. \
             Prends ton temps entre les exercices : c'est la précision qui compte.",
            "Les licences et l'aptitude médicale",
            &["lic-europeennes", "fh-performances"],
            vec![
                decoller(),
                obj("Montée stabilisée à 74 kt (± 5 kt) pendant 20 s", Montee { kt: 74.0, tol: 5.0, s: 20.0 }),
                obj("Monter à 4 000 ft", Altitude(4000.0)),
                obj("Palier à 4 000 ft (± 100 ft) pendant 30 s", Palier { alt: 4000.0, tol: 100.0, s: 30.0 }),
                obj("Virage de 360° à 30° (± 5°)", Virage { incl: 30.0, tol: 5.0, tour: 360.0 }),
                obj("Vol lent à 60 kt (± 5 kt) pendant 20 s", VolLent { kt: 60.0, tol: 5.0, s: 20.0 }),
                obj("Décrocher puis récupérer (perte < 300 ft)", Decrochage { perte: 300.0 }),
                obj("Descente stabilisée à 80 kt (± 8 kt) pendant 20 s", Descente { kt: 80.0, tol: 8.0, s: 20.0 }),
                obj("Poser de précision (< 300 ft/min)", Land(300.0)),
            ],
            1200,
            600,
        ),
    ]
}

/// Raison pour laquelle la mission `i` n'est pas encore ouverte (`None` = ouverte).
/// Règle : la mission précédente validée (70/100) et les leçons liées réussies
/// (quiz à 70 %, une leçon sans quiz ne bloque pas). Dev : `ACADEMIE_PARCOURS_LIBRE=1`.
pub(crate) fn verrou_mission(career: &Career, i: usize, titres: &dyn Fn(&str) -> String) -> Option<String> {
    if std::env::var("ACADEMIE_PARCOURS_LIBRE").is_ok() {
        return None;
    }
    let liste = missions();
    let m = liste.get(i)?;
    // Un vol déjà validé reste ouvert (on peut le refaire pour s'entraîner).
    if career.has_completed(&m.id) {
        return None;
    }
    if i > 0 && !career.has_completed(&liste[i - 1].id) {
        return Some(format!("Valide d'abord le vol précédent : « {} ».", liste[i - 1].title));
    }
    let manque: Vec<String> = m
        .cours
        .iter()
        .filter(|c| pages::quiz_len(c) > 0 && !career.quiz_passed(c))
        .map(|c| format!("« {} »", titres(c)))
        .collect();
    if manque.is_empty() {
        None
    } else {
        Some(format!("Cours à valider avant ce vol (quiz à 70 %) : {}.", manque.join(", ")))
    }
}

/// Suivi de l'exercice en cours (remis à zéro à chaque nouvel exercice).
#[derive(Default, Clone, Copy, Debug)]
pub(crate) struct Suivi {
    /// Temps tenu d'affilée dans les tolérances (s).
    pub(crate) chrono: f32,
    /// Degrés tournés (virage).
    pub(crate) cumul: f32,
    cap_prec: Option<f32>,
    /// Altitude de référence (vol lent) ou de début de décrochage (ft).
    ref_alt: Option<f32>,
    /// Altitude mini atteinte depuis le décrochage (ft).
    min_alt: f32,
    /// Phase armée (décroché / passé sous la hauteur de remise de gaz).
    arme: bool,
}

/// Ce que l'exercice observe à chaque image.
#[derive(Default, Clone, Copy, Debug)]
pub(crate) struct Mesure {
    pub(crate) au_sol: bool,
    pub(crate) alt_ft: f32,
    pub(crate) hauteur_ft: f32,
    pub(crate) kt: f32,
    pub(crate) vario: f32,
    pub(crate) cap: f32,
    pub(crate) incl: f32,
    pub(crate) decroche: bool,
    pub(crate) nord: f32,
    pub(crate) est: f32,
    pub(crate) alt_m: f32,
    pub(crate) air_secs: f32,
    pub(crate) moteur: bool,
    /// Clairances radio obtenues (bits de `radio::clairance`).
    pub(crate) radio: u16,
}

/// Chrono d'un exercice « tenu d'affilée » : avance si `ok`, repart à zéro sinon.
fn tenir(su: &mut Suivi, ok: bool, dt: f32, s: f32) -> bool {
    su.chrono = if ok { su.chrono + dt } else { 0.0 };
    su.chrono >= s
}

/// Évalue l'exercice en cours ; vrai quand il est réussi.
pub(crate) fn evaluer(kind: ObjKind, su: &mut Suivi, me: &Mesure, dt: f32) -> bool {
    let vol = !me.au_sol;
    match kind {
        ObjKind::Takeoff => vol && me.air_secs > 1.0,
        ObjKind::Altitude(a) => me.alt_ft >= a,
        ObjKind::Heading(h, tol) => vol && heading_diff(me.cap, h) <= tol,
        ObjKind::Palier { alt, tol, s } => {
            tenir(su, vol && (me.alt_ft - alt).abs() <= tol && me.vario.abs() < 300.0, dt, s)
        }
        ObjKind::Montee { kt, tol, s } => tenir(su, vol && (me.kt - kt).abs() <= tol && me.vario > 300.0, dt, s),
        ObjKind::Descente { kt, tol, s } => {
            tenir(su, vol && (me.kt - kt).abs() <= tol && (-1000.0..=-300.0).contains(&me.vario), dt, s)
        }
        ObjKind::Plane { kt, tol, s } => tenir(su, vol && (me.kt - kt).abs() <= tol, dt, s),
        ObjKind::VolLent { kt, tol, s } => {
            // L'altitude de référence est prise dès que la vitesse est atteinte.
            let dans_vitesse = vol && (me.kt - kt).abs() <= tol && !me.decroche;
            if dans_vitesse && su.ref_alt.is_none() {
                su.ref_alt = Some(me.alt_ft);
            }
            let alt_ok = su.ref_alt.is_some_and(|r| (me.alt_ft - r).abs() <= 150.0);
            if !dans_vitesse || !alt_ok {
                su.ref_alt = if dans_vitesse { Some(me.alt_ft) } else { None };
            }
            tenir(su, dans_vitesse && alt_ok, dt, s)
        }
        ObjKind::Virage { incl, tol, tour } => {
            if let Some(p) = su.cap_prec {
                let d = crate::aerodrome::heading_delta(me.cap, p);
                // Plus de 30° en une image : saut de position (rechargement), pas un virage.
                if vol && (me.incl.abs() - incl).abs() <= tol && d.abs() < 30.0 {
                    su.cumul += d;
                }
            }
            su.cap_prec = Some(me.cap);
            su.cumul.abs() >= tour
        }
        ObjKind::Decrochage { perte } => {
            if !vol {
                return false;
            }
            if me.decroche && !su.arme {
                su.arme = true;
                su.ref_alt = Some(me.alt_ft);
                su.min_alt = me.alt_ft;
            }
            if su.arme {
                su.min_alt = su.min_alt.min(me.alt_ft);
                // Récupéré : plus décroché, vitesse revenue, avion qui remonte.
                if !me.decroche && me.kt > 60.0 && me.vario > 0.0 {
                    let perdu = su.ref_alt.unwrap_or(me.alt_ft) - su.min_alt;
                    su.arme = false;
                    su.ref_alt = None;
                    return perdu <= perte;
                }
            }
            false
        }
        ObjKind::RemiseDeGaz { h } => {
            let pres_terrain = crate::aerodrome::airfield_distance(me.nord, me.est) < 4000.0;
            if vol && pres_terrain && me.hauteur_ft < h && me.air_secs > 20.0 {
                su.arme = true;
            }
            su.arme && vol && me.hauteur_ft > h + 300.0 && me.vario > 0.0
        }
        ObjKind::Survol { lat, lon, r } => {
            let (n, e) = crate::region::geo_to_local(lat, lon);
            vol && Vec2::new(me.nord - n, me.est - e).length() <= r
        }
        ObjKind::Ils { s } => {
            let a = crate::aerodrome::approach05(me.nord, me.est, me.alt_m);
            let axe = a.lat.atan2(a.to_loc.max(1.0)).to_degrees();
            let ok = vol && a.to_td > 300.0 && axe.abs() <= 1.0 && (a.slope_deg - 3.0).abs() <= 0.6;
            tenir(su, ok, dt, s)
        }
        ObjKind::MoteurEnMarche => me.moteur,
        ObjKind::Radio(bits) => me.radio & bits == bits,
        ObjKind::PointArret => {
            let (along, lat) = crate::aerodrome::ned_to_rwy(me.nord, me.est);
            me.au_sol && lat.abs() < 130.0 && along.abs() < crate::aerodrome::RWY_LEN / 2.0 + 60.0
        }
        ObjKind::Eloignement(m) => vol && crate::aerodrome::airfield_distance(me.nord, me.est) > m,
        ObjKind::Land(_) => false, // évalué au toucher des roues
    }
}

/// Avancement de l'exercice en cours, pour le panneau (« 12 / 30 s »).
pub(crate) fn avancement(kind: ObjKind, su: &Suivi) -> Option<String> {
    match kind {
        ObjKind::Palier { s, .. }
        | ObjKind::Montee { s, .. }
        | ObjKind::Descente { s, .. }
        | ObjKind::Plane { s, .. }
        | ObjKind::VolLent { s, .. }
        | ObjKind::Ils { s } => Some(format!("{:.0} / {s:.0} s", su.chrono.min(s))),
        ObjKind::Virage { tour, .. } => Some(format!("{:.0} / {tour:.0}°", su.cumul.abs().min(tour))),
        ObjKind::Decrochage { .. } if su.arme => Some("décroché : récupère !".into()),
        ObjKind::RemiseDeGaz { .. } if su.arme => Some("remets les gaz !".into()),
        _ => None,
    }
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
    /// Suivi de l'exercice en cours et dernier exercice annoncé.
    pub(crate) suivi: Suivi,
    pub(crate) annonce: Option<usize>,
    pub(crate) panne_faite: bool,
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
    /// Bonnes pratiques saluées par l'instructeur pendant le vol.
    pub(crate) points_forts: Vec<String>,
}

impl ActiveMission {
    /// Exercice en cours : le premier objectif non accompli.
    pub(crate) fn courant(&self) -> Option<usize> {
        self.done.iter().position(|d| !d)
    }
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
            .add_systems(Update, journal_etats)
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
    mut radio: ResMut<crate::radio::Radio>,
    piste: Res<crate::aerodrome::Piste>,
) {
    let Some(p) = req.0.take() else { return };
    career.cancel_flight(&p);
    // Nouveau vol : fréquences et clairances remises à zéro.
    radio.nouveau_vol();

    let mut mission_lancee = None;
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
                prev_ground: m.depart_finale.is_none(),
                ..Default::default()
            };
            sel.chosen_scenario = format!("Mission : {}", m.title);
            mission_lancee = Some(m.clone());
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

    // Météo : celle du jour, ou le vent imposé par la mission (vent de travers…).
    let meteo = match mission_lancee.as_ref().and_then(|m| m.vent) {
        Some((dir, kt)) => fdm::Weather::from_bearing(
            dir,
            kt / MS_TO_KT,
            2.0,
            0.2,
            crate::world::FIELD_ELEV_M + 1500.0,
            crate::world::FIELD_ELEV_M + 2800.0,
            0.5,
        ),
        None => crate::default_weather(),
    };
    // Départ en finale (approche ILS) : en vol, moteur tournant, sans visite prévol.
    if let Some((dist, h, kt)) = mission_lancee.as_ref().and_then(|m| m.depart_finale) {
        sim.0 = Simulation::new(
            crate::fleet::aircraft(&code),
            crate::aerodrome::final_approach_state(dist, h, kt / MS_TO_KT),
        )
        .with_weather(meteo);
        *route = crate::plan_vol::RouteActive::default();
        *flight = crate::FlightInput { throttle: 0.45, parking: false, mixture_cmd: 1.0, ..Default::default() };
        flight.feux.nav = true;
        flight.feux.balise = true;
        *landing = crate::Landing::default();
        clock.hours = p.hour as f32;
        next.set(AppState::Flight);
        return;
    }

    // Nouveau vol propre, au sol, à l'heure prévue.
    // Départ aligné sur la piste, ou au parking de l'aéroclub (vols « roulage et radio »).
    let depart = if mission_lancee.as_ref().is_some_and(|m| m.depart_parking) {
        crate::aerodrome::parking_aeroclub_state()
    } else if mission_lancee.is_some() {
        crate::aerodrome::runway_start_state()
    } else {
        // Vol libre : aligné sur la piste en service (face au vent).
        crate::aerodrome::runway_start_state_piste(*piste)
    };
    sim.0 = Simulation::new(crate::fleet::aircraft(&code), depart).with_weather(meteo);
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

/// Journal des changements d'écran (diagnostic des enchaînements).
fn journal_etats(mut ev: EventReader<StateTransitionEvent<AppState>>) {
    for e in ev.read() {
        info!("écran : {:?} → {:?}", e.exited, e.entered);
    }
}

fn track_mission(
    mut sim: ResMut<crate::Sim>,
    time: Res<Time>,
    mut ins: ResMut<crate::instructeur::Instructeur>,
    mut am: ResMut<ActiveMission>,
    mut career: ResMut<Career>,
    mut next: ResMut<NextState<AppState>>,
    radio: Res<crate::radio::Radio>,
) {
    if !am.active || am.finished || am.idx.is_none() {
        return;
    }
    let m = missions()[am.idx.unwrap()].clone();
    let dt = time.delta_secs();

    let on_ground = sim.0.telemetry.on_ground;
    let alt_m = sim.0.state.altitude();
    if sim.0.telemetry.stalled {
        am.stalled_ever = true;
    }
    if !on_ground {
        am.air_secs += dt;
    }
    let me = Mesure {
        au_sol: on_ground,
        alt_ft: sim.0.indicated_altitude() * M_TO_FT,
        hauteur_ft: (alt_m - crate::world::FIELD_ELEV_M) * M_TO_FT,
        kt: sim.0.telemetry.airspeed * MS_TO_KT,
        vario: sim.0.state.vertical_speed() * MS_TO_FPM,
        cap: sim.0.state.heading_deg(),
        incl: sim.0.state.roll_deg(),
        decroche: sim.0.telemetry.stalled,
        nord: sim.0.state.position.x,
        est: sim.0.state.position.y,
        alt_m,
        air_secs: am.air_secs,
        moteur: sim.0.engine_running,
        radio: radio.obtenues,
    };

    // Exercices dans l'ordre : seul l'exercice en cours est évalué.
    if let Some(i) = am.courant() {
        if am.annonce != Some(i) {
            am.annonce = Some(i);
            am.suivi = Suivi::default();
            if m.panne_a == Some(i) && !am.panne_faite {
                am.panne_faite = true;
                sim.0.fail_engine();
                ins.annoncer("Panne moteur ! Tiens soixante-huit nœuds, choisis un terrain, check-list de panne, puis MAYDAY à la radio.");
            } else if i > 0 && !matches!(m.objectives[i].kind, ObjKind::Land(_)) {
                ins.annoncer(&format!("Exercice suivant : {}.", m.objectives[i].label));
            }
        }
        let kind = m.objectives[i].kind;
        let mut su = am.suivi;
        if evaluer(kind, &mut su, &me, dt) {
            am.done[i] = true;
        }
        am.suivi = su;
    }

    // Toucher des roues après un vrai vol → débriefing.
    if on_ground && !am.prev_ground && am.air_secs > 8.0 {
        let sink = (-sim.0.state.vertical_speed() * MS_TO_FPM).max(0.0);
        finalize_mission(&mut am, &mut career, &m, sink, &ins.observations);
        am.points_forts = ins.bravos.iter().map(|b| b.point_fort().to_string()).collect();
        next.set(AppState::Debrief);
    }
    am.prev_ground = on_ground;
}

fn update_mission_hud(
    am: Res<ActiveMission>,
    mut q: Query<(&mut Text, &Parent), With<MissionHud>>,
    mut panels: Query<&mut Node>,
) {
    let s = match (am.active && !am.finished).then_some(am.idx).flatten() {
        Some(idx) => {
            let m = missions()[idx].clone();
            let courant = am.courant();
            let mut s = format!("VOL ENCADRÉ · {}\n{}\n\n", m.phase.to_uppercase(), m.title);
            for (i, o) in m.objectives.iter().enumerate() {
                let fait = am.done.get(i).copied().unwrap_or(false);
                let puce = if fait {
                    "✔"
                } else if Some(i) == courant {
                    "▶"
                } else {
                    "○"
                };
                s.push_str(&format!("{puce}  {}", o.label));
                if Some(i) == courant {
                    if let Some(a) = avancement(o.kind, &am.suivi) {
                        s.push_str(&format!("  ({a})"));
                    }
                }
                s.push('\n');
            }
            s
        }
        None => String::new(),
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

/// Note sur 100 : chaque exercice réussi rapporte ses points, le poser est noté
/// sur sa douceur ; décrochage involontaire et corrections de l'instructeur
/// retirent des points.
pub(crate) fn noter(m: &Mission, done: &mut [bool], sink: f32, decroche_involontaire: bool, penalite: u32) -> u32 {
    let mut got = 0u32;
    let mut max = 0u32;
    for (i, o) in m.objectives.iter().enumerate() {
        let p = o.kind.poids();
        let g = match o.kind {
            ObjKind::Land(target) => {
                done[i] = sink <= target;
                // Qualité du poser (indépendante du seuil de la mission).
                if sink < 150.0 {
                    35
                } else if sink < 300.0 {
                    28
                } else if sink < 500.0 {
                    16
                } else {
                    6
                }
            }
            _ if done[i] => p,
            _ => 0,
        };
        got += g;
        max += p;
    }
    let mut note = (got * 100 / max.max(1)).min(100);
    if decroche_involontaire {
        note = note.saturating_sub(10);
    }
    note.saturating_sub(penalite)
}

/// Calcule la note, la mention et les récompenses, et les applique à la carrière.
fn finalize_mission(
    am: &mut ActiveMission,
    career: &mut Career,
    m: &Mission,
    sink: f32,
    observations: &std::collections::HashMap<crate::instructeur::Correction, u32>,
) {
    use crate::instructeur::Correction;
    // Décrochage et vol lent demandés : ce ne sont pas des fautes.
    let exercice_lent = m.objectives.iter().any(|o| matches!(o.kind, ObjKind::Decrochage { .. } | ObjKind::VolLent { .. }));
    let observations: std::collections::HashMap<Correction, u32> = observations
        .iter()
        .filter(|(c, _)| !(exercice_lent && matches!(c, Correction::Decrochage | Correction::VitesseFaible)))
        .map(|(c, n)| (*c, *n))
        .collect();
    let penalite = crate::instructeur::penalite(&observations);
    let note = noter(m, &mut am.done, sink, am.stalled_ever && !exercice_lent, penalite);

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
    if first {
        career.completed.push(m.id.clone());
    }
    career.save();

    am.finished = true;
    am.sink_fpm = sink;
    am.note = note;
    am.mention = mention;
    am.gained_xp = gained_xp;
    am.gained_credits = gained_credits;
    am.first_time = first;
}

/// Fin de mission (sortie du débriefing) : plus de suivi d'objectifs.
fn end_mission(mut am: ResMut<ActiveMission>) {
    am.active = false;
}

#[cfg(test)]
mod tests_programme {
    use super::*;

    fn mesure() -> Mesure {
        Mesure { alt_ft: 3000.0, hauteur_ft: 1950.0, kt: 95.0, cap: 50.0, air_secs: 60.0, ..Default::default() }
    }

    #[test]
    fn programme_coherent() {
        let liste = missions();
        assert!(liste.len() >= 12);
        let codes: Vec<String> = pages::fallback_lessons().into_iter().map(|l| l.code).collect();
        let mut ids = std::collections::HashSet::new();
        for m in &liste {
            assert!(ids.insert(m.id.clone()), "identifiant en double : {}", m.id);
            assert!(!m.cours.is_empty(), "{} : aucune leçon liée", m.id);
            for c in &m.cours {
                assert!(codes.contains(c), "{} : leçon inconnue {c}", m.id);
            }
            assert!(matches!(m.objectives.last().map(|o| o.kind), Some(ObjKind::Land(_))), "{} : doit finir par un poser", m.id);
            if let Some(p) = m.panne_a {
                assert!(p < m.objectives.len());
            }
        }
        // Les anciens identifiants restent valides (carrières déjà enregistrées).
        for id in ["circuit", "montee", "approche"] {
            assert!(liste.iter().any(|m| m.id == id));
        }
    }

    #[test]
    fn missions_ouvertes_dans_l_ordre() {
        let titre = |c: &str| c.to_string();
        let mut c = Career::default();
        // Rien de validé : la 1re attend ses cours, la 2e le vol précédent.
        assert!(verrou_mission(&c, 0, &titre).is_some());
        assert!(verrou_mission(&c, 1, &titre).unwrap().contains("vol précédent"));
        for l in &missions()[0].cours {
            c.quiz_best.push((l.clone(), 80));
        }
        assert!(verrou_mission(&c, 0, &titre).is_none());
        c.completed.push(missions()[0].id.clone());
        assert!(!verrou_mission(&c, 1, &titre).unwrap_or_default().contains("vol précédent"));
    }

    #[test]
    fn palier_tenu_d_affilee() {
        let k = ObjKind::Palier { alt: 3000.0, tol: 100.0, s: 30.0 };
        let mut su = Suivi::default();
        let mut me = mesure();
        for _ in 0..20 {
            assert!(!evaluer(k, &mut su, &me, 1.0));
        }
        me.alt_ft = 3200.0; // sorti des tolérances : le chrono repart de zéro
        evaluer(k, &mut su, &me, 1.0);
        assert_eq!(su.chrono, 0.0);
        me.alt_ft = 3050.0;
        let ok = (0..31).any(|_| evaluer(k, &mut su, &me, 1.0));
        assert!(ok);
    }

    #[test]
    fn virage_compte_les_degres_a_la_bonne_inclinaison() {
        let k = ObjKind::Virage { incl: 30.0, tol: 5.0, tour: 360.0 };
        let mut su = Suivi::default();
        let mut me = mesure();
        me.incl = 10.0; // trop peu incliné : ne compte pas
        for i in 0..100 {
            me.cap = (50.0 + i as f32 * 2.0) % 360.0;
            evaluer(k, &mut su, &me, 0.1);
        }
        assert!(su.cumul.abs() < 1.0);
        me.incl = -31.0; // virage à gauche, cap décroissant
        let mut fini = false;
        for i in 0..400 {
            me.cap = (50.0 - i as f32 * 1.0).rem_euclid(360.0);
            fini |= evaluer(k, &mut su, &me, 0.1);
        }
        assert!(fini);
    }

    #[test]
    fn decrochage_recupere_ou_a_refaire() {
        let k = ObjKind::Decrochage { perte: 300.0 };
        let mut su = Suivi::default();
        let mut me = Mesure { alt_ft: 4000.0, kt: 45.0, decroche: true, air_secs: 99.0, ..Default::default() };
        assert!(!evaluer(k, &mut su, &me, 0.1));
        me.alt_ft = 3600.0; // 400 ft perdus
        me.decroche = false;
        me.kt = 70.0;
        me.vario = 200.0;
        assert!(!evaluer(k, &mut su, &me, 0.1), "trop d'altitude perdue : à refaire");
        // Deuxième essai propre.
        me.decroche = true;
        me.kt = 45.0;
        evaluer(k, &mut su, &me, 0.1);
        me.alt_ft = 3450.0;
        me.decroche = false;
        me.kt = 70.0;
        assert!(evaluer(k, &mut su, &me, 0.1));
    }

    #[test]
    fn remise_de_gaz_apres_passage_bas() {
        let k = ObjKind::RemiseDeGaz { h: 200.0 };
        let mut su = Suivi::default();
        let (n, e) = crate::aerodrome::rwy_to_ned(-1500.0, 0.0);
        let mut me = Mesure { nord: n, est: e, hauteur_ft: 600.0, vario: 500.0, air_secs: 300.0, ..Default::default() };
        assert!(!evaluer(k, &mut su, &me, 0.1), "pas encore descendu");
        me.hauteur_ft = 150.0;
        me.vario = -500.0;
        evaluer(k, &mut su, &me, 0.1);
        me.hauteur_ft = 520.0;
        me.vario = 600.0;
        assert!(evaluer(k, &mut su, &me, 0.1));
    }

    #[test]
    fn note_du_poser_et_des_exercices() {
        let m = &missions()[0];
        let mut done = vec![true; m.objectives.len()];
        assert_eq!(noter(m, &mut done, 100.0, false, 0), 100);
        let mut done = vec![false; m.objectives.len()];
        done[0] = true;
        assert!(noter(m, &mut done, 100.0, false, 0) < 70);
    }
}
