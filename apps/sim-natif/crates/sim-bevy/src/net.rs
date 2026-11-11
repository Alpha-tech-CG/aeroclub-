//! Pont réseau vers le backend Java (Jalon 3).
//!
//! Au lancement, on récupère le catalogue (avions / scénarios) et la version
//! d'assets. **Tout se passe sur un thread dédié** : la boucle de jeu n'est
//! jamais bloquée, et si le backend est injoignable le jeu reste parfaitement
//! jouable (mode hors ligne). Priorité stabilité > tout le reste.

// Les DTOs reflètent le contrat JSON du backend ; certains champs ne sont pas
// encore lus côté client (ils serviront à l'affichage détaillé du catalogue).
#![allow(dead_code)]

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// URL du backend ; surchargable par la variable d'environnement.
const DEFAULT_BASE_URL: &str = "http://localhost:8080";
const ENV_BASE_URL: &str = "ACADEMIE_BACKEND_URL";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AircraftDto {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub manufacturer: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub cruise_speed_kt: Option<i32>,
    #[serde(default)]
    pub service_ceiling_ft: Option<i32>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioDto {
    pub code: String,
    pub title: String,
    #[serde(default)]
    pub airport_icao: Option<String>,
    #[serde(default)]
    pub difficulty: Option<i32>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LessonDto {
    pub code: String,
    pub module: String,
    pub title: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub scenario_code: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub latest_version: i64,
    #[serde(default)]
    pub since_version: i64,
    #[serde(default)]
    pub entries: Vec<ManifestEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestEntry {
    pub path: String,
    pub asset_type: String,
    pub version: i64,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub revoked: bool,
}

/// Données catalogue récupérées avec succès.
#[derive(Debug, Clone)]
pub struct CatalogData {
    pub aircraft: Vec<AircraftDto>,
    pub scenarios: Vec<ScenarioDto>,
    pub lessons: Vec<LessonDto>,
    pub latest_asset_version: i64,
}

/// État de la liaison backend, affiché au HUD.
#[derive(Debug, Clone)]
pub enum BackendStatus {
    Connecting,
    Online(CatalogData),
    Offline(String),
}

/// Ressource Bevy : état courant + boîte partagée remplie par le thread réseau.
#[derive(Resource)]
pub struct Backend {
    pub status: BackendStatus,
    slot: Arc<Mutex<Option<BackendStatus>>>,
}

impl Backend {
    fn start() -> Self {
        let base = std::env::var(ENV_BASE_URL).unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
        let slot = Arc::new(Mutex::new(None));
        let slot_bg = slot.clone();
        thread::spawn(move || {
            let status = fetch_catalog(&base);
            if let Ok(mut guard) = slot_bg.lock() {
                *guard = Some(status);
            }
        });
        Self { status: BackendStatus::Connecting, slot }
    }
}

/// Récupère catalogue + version d'assets. Jamais de panique : toute erreur
/// devient un `Offline(message)`.
fn fetch_catalog(base: &str) -> BackendStatus {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(4))
        .build();

    let aircraft: Vec<AircraftDto> = match agent.get(&format!("{base}/api/catalog/aircraft")).call() {
        Ok(resp) => match resp.into_json() {
            Ok(v) => v,
            Err(e) => return BackendStatus::Offline(format!("JSON avions invalide: {e}")),
        },
        Err(e) => return BackendStatus::Offline(format!("catalogue injoignable: {e}")),
    };

    // Scénarios et manifeste sont optionnels : on n'échoue pas si absents.
    let scenarios: Vec<ScenarioDto> = agent
        .get(&format!("{base}/api/catalog/scenarios"))
        .call()
        .ok()
        .and_then(|r| r.into_json().ok())
        .unwrap_or_default();

    let latest_asset_version = agent
        .get(&format!("{base}/api/updates/manifest?sinceVersion=0"))
        .call()
        .ok()
        .and_then(|r| r.into_json::<Manifest>().ok())
        .map(|m| m.latest_version)
        .unwrap_or(0);

    // Leçons : on récupère la liste puis le détail (contenu) de chacune.
    let lessons: Vec<LessonDto> = agent
        .get(&format!("{base}/api/catalog/lessons"))
        .call()
        .ok()
        .and_then(|r| r.into_json::<Vec<LessonDto>>().ok())
        .unwrap_or_default()
        .into_iter()
        .map(|l| {
            agent
                .get(&format!("{base}/api/catalog/lessons/{}", l.code))
                .call()
                .ok()
                .and_then(|r| r.into_json::<LessonDto>().ok())
                .unwrap_or(l)
        })
        .collect();

    BackendStatus::Online(CatalogData { aircraft, scenarios, lessons, latest_asset_version })
}

/// Récupère le résultat du thread réseau quand il arrive (non bloquant).
fn poll_backend(mut backend: ResMut<Backend>) {
    // On ne réagit qu'une fois (tant qu'on est encore en "Connecting").
    if !matches!(backend.status, BackendStatus::Connecting) {
        return;
    }
    let received = backend.slot.lock().ok().and_then(|mut g| g.take());
    if let Some(status) = received {
        match &status {
            BackendStatus::Online(d) => info!(
                "Backend en ligne : {} avion(s), {} scénario(s), assets v{}",
                d.aircraft.len(),
                d.scenarios.len(),
                d.latest_asset_version
            ),
            BackendStatus::Offline(msg) => info!("Backend hors ligne ({msg}) — jeu jouable hors ligne"),
            BackendStatus::Connecting => {}
        }
        backend.status = status;
    }
}

// ---------------------------------------------------------------------------
// Session authentifiée (JWT) : enregistre la progression du joueur.
// ---------------------------------------------------------------------------
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Creds {
    username: String,
    password: String,
}

#[derive(Deserialize)]
struct AuthResp {
    token: String,
    #[serde(default)]
    username: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FlightReq {
    aircraft_code: String,
    scenario_code: String,
    duration_minutes: f64,
    landing_sink_fpm: Option<f64>,
}

#[derive(Serialize)]
struct QuizReq {
    answers: Vec<i32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SyllabusResp {
    progress_percent: i32,
}

/// État de la dernière tentative d'authentification (pour l'écran de login).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AuthStatus {
    Idle,
    Pending,
    Ok,
    Failed,
}

/// Session auprès du backend : jeton JWT + progression, sur threads dédiés.
#[derive(Resource, Clone)]
pub struct Session {
    base: String,
    token: Arc<Mutex<Option<String>>>,
    username: Arc<Mutex<String>>,
    syllabus_pct: Arc<Mutex<Option<i32>>>,
    status: Arc<Mutex<AuthStatus>>,
}

impl Session {
    /// Démarre la session SANS se connecter (l'écran de login s'en charge). Un
    /// auto-login de dev a lieu seulement si ACADEMIE_USER + ACADEMIE_PASS sont
    /// définis dans l'environnement.
    pub fn start() -> Self {
        let base = std::env::var(ENV_BASE_URL).unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
        let s = Self {
            base,
            token: Arc::new(Mutex::new(None)),
            username: Arc::new(Mutex::new(String::new())),
            syllabus_pct: Arc::new(Mutex::new(None)),
            status: Arc::new(Mutex::new(AuthStatus::Idle)),
        };
        if let (Ok(u), Ok(p)) = (std::env::var("ACADEMIE_USER"), std::env::var("ACADEMIE_PASS")) {
            s.spawn_auth(u, p);
        }
        s
    }

    /// Lance une authentification (login ; crée le compte s'il n'existe pas).
    pub fn login(&self, user: &str, pass: &str) {
        self.spawn_auth(user.to_string(), pass.to_string());
    }

    /// État de la dernière tentative d'authentification.
    pub fn auth_status(&self) -> AuthStatus {
        self.status.lock().map(|s| *s).unwrap_or(AuthStatus::Idle)
    }

    fn spawn_auth(&self, user: String, pass: String) {
        let base = self.base.clone();
        let (token, uname, syl, status) = (
            self.token.clone(),
            self.username.clone(),
            self.syllabus_pct.clone(),
            self.status.clone(),
        );
        if let Ok(mut st) = status.lock() {
            *st = AuthStatus::Pending;
        }
        thread::spawn(move || {
            if let Some((tok, name)) = authenticate(&base, &user, &pass) {
                if let Ok(mut t) = token.lock() {
                    *t = Some(tok.clone());
                }
                if let Ok(mut u) = uname.lock() {
                    *u = name;
                }
                if let Some(p) = fetch_syllabus_pct(&base, &tok) {
                    if let Ok(mut sp) = syl.lock() {
                        *sp = Some(p);
                    }
                }
                if let Ok(mut st) = status.lock() {
                    *st = AuthStatus::Ok;
                }
            } else if let Ok(mut st) = status.lock() {
                *st = AuthStatus::Failed;
            }
        });
    }

    pub fn is_authed(&self) -> bool {
        self.token.lock().ok().map(|t| t.is_some()).unwrap_or(false)
    }

    pub fn username(&self) -> String {
        self.username.lock().ok().map(|u| u.clone()).unwrap_or_default()
    }

    pub fn syllabus_pct(&self) -> Option<i32> {
        self.syllabus_pct.lock().ok().and_then(|p| *p)
    }

    /// Enregistre un vol (ignoré en silence si non authentifié).
    pub fn record_flight(&self, aircraft_code: &str, scenario_code: &str, minutes: f64, sink_fpm: Option<f64>) {
        let (base, token) = (self.base.clone(), self.token.clone());
        let (ac, sc) = (aircraft_code.to_string(), scenario_code.to_string());
        thread::spawn(move || {
            let Some(tok) = token.lock().ok().and_then(|t| t.clone()) else {
                return;
            };
            let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(4)).build();
            let _ = agent
                .post(&format!("{base}/api/me/flights"))
                .set("Authorization", &format!("Bearer {tok}"))
                .send_json(FlightReq {
                    aircraft_code: ac,
                    scenario_code: sc,
                    duration_minutes: minutes,
                    landing_sink_fpm: sink_fpm,
                });
        });
    }

    /// Envoie les réponses du quiz au backend (correction + progression serveur),
    /// puis rafraîchit l'avancement. Ignoré si non authentifié.
    pub fn submit_quiz(&self, lesson_code: &str, answers: Vec<i32>) {
        let (base, token, syl) = (self.base.clone(), self.token.clone(), self.syllabus_pct.clone());
        let code = lesson_code.to_string();
        thread::spawn(move || {
            let Some(tok) = token.lock().ok().and_then(|t| t.clone()) else {
                return;
            };
            let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(4)).build();
            let _ = agent
                .post(&format!("{base}/api/me/lessons/{code}/quiz"))
                .set("Authorization", &format!("Bearer {tok}"))
                .send_json(QuizReq { answers });
            if let Some(p) = fetch_syllabus_pct(&base, &tok) {
                if let Ok(mut sp) = syl.lock() {
                    *sp = Some(p);
                }
            }
        });
    }
}

/// Login, ou création de compte si le login échoue. Renvoie (jeton, nom).
fn authenticate(base: &str, user: &str, pass: &str) -> Option<(String, String)> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(4)).build();
    let creds = Creds { username: user.to_string(), password: pass.to_string() };
    if let Ok(resp) = agent.post(&format!("{base}/api/auth/login")).send_json(&creds) {
        if let Ok(a) = resp.into_json::<AuthResp>() {
            return Some((a.token, a.username.unwrap_or_else(|| user.to_string())));
        }
    }
    if let Ok(resp) = agent.post(&format!("{base}/api/auth/register")).send_json(&creds) {
        if let Ok(a) = resp.into_json::<AuthResp>() {
            return Some((a.token, a.username.unwrap_or_else(|| user.to_string())));
        }
    }
    None
}

fn fetch_syllabus_pct(base: &str, token: &str) -> Option<i32> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(4)).build();
    agent
        .get(&format!("{base}/api/me/syllabus"))
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .ok()
        .and_then(|r| r.into_json::<SyllabusResp>().ok())
        .map(|s| s.progress_percent)
}

/// Plugin : démarre la requête catalogue + la session, surveille la réponse.
pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Backend::start())
            .insert_resource(Session::start())
            .add_systems(Update, poll_backend);
    }
}
