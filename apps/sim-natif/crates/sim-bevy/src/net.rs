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
#[serde(rename_all = "camelCase")]
struct AuthResp {
    token: String,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    display_name: Option<String>,
}

/// Corps d'erreur du backend : `message` est en français, affichable tel quel.
#[derive(Deserialize)]
struct ErrBody {
    #[serde(default)]
    message: Option<String>,
}

/// Réponse « compte créé / code envoyé » (POST /register et /resend).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PendingResp {
    email: String,
    #[serde(default)]
    channel: Option<String>,
    #[serde(default)]
    destination: String,
    #[serde(default)]
    message: String,
}

/// Données du formulaire d'inscription (POST /api/auth/register).
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RegisterData {
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: String,
    /// Format ISO « AAAA-MM-JJ ».
    pub birth_date: String,
    pub address: String,
    pub password: String,
    pub password_confirm: String,
    /// « EMAIL » ou « SMS ».
    pub channel: String,
    pub consent: bool,
}

/// Compte en attente de confirmation : où le code a été envoyé.
#[derive(Clone, Debug, Default)]
pub struct PendingInfo {
    pub email: String,
    /// « EMAIL » ou « SMS ».
    pub channel: String,
    /// Destination masquée (« j***@mail.cg », « +242 ••• ••67 »).
    pub destination: String,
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

/// État de la dernière demande d'authentification (pages de connexion).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AuthStatus {
    Idle,
    /// Requête en cours.
    Pending,
    /// Connecté (jeton reçu).
    Ok,
    /// Refus ou erreur : voir `auth_message()`.
    Failed,
    /// Compte créé (ou code renvoyé) : saisir le code reçu.
    CodeSent,
    /// Connexion refusée car le compte n'est pas encore confirmé.
    NeedsVerification,
}

/// Synthèse du carnet de vol (GET /api/me/flights/stats).
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FlightStatsDto {
    pub flights: i64,
    pub total_hours: f64,
    #[serde(default)]
    pub best_landing_fpm: Option<f64>,
    pub scenarios_completed: i64,
}

/// Un vol du carnet (GET /api/me/flights).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlightLogDto {
    pub aircraft_code: String,
    #[serde(default)]
    pub scenario_code: Option<String>,
    pub duration_minutes: f64,
    #[serde(default)]
    pub landing_sink_fpm: Option<f64>,
    #[serde(default)]
    pub at: String,
}

#[derive(Debug, Clone)]
pub struct CarnetData {
    pub stats: FlightStatsDto,
    pub flights: Vec<FlightLogDto>,
}

/// État du chargement du carnet de vol.
#[derive(Debug, Clone)]
pub enum CarnetState {
    Idle,
    Loading,
    Ready(CarnetData),
    Error,
}

/// Session auprès du backend : jeton JWT + progression, sur threads dédiés.
#[derive(Resource, Clone)]
pub struct Session {
    base: String,
    token: Arc<Mutex<Option<String>>>,
    username: Arc<Mutex<String>>,
    syllabus_pct: Arc<Mutex<Option<i32>>>,
    status: Arc<Mutex<AuthStatus>>,
    auth_error: Arc<Mutex<String>>,
    pending: Arc<Mutex<Option<PendingInfo>>>,
    carnet: Arc<Mutex<CarnetState>>,
}

/// Demande d'authentification exécutée sur un thread dédié.
enum AuthCall {
    Login { login: String, password: String },
    Register(RegisterData),
    Verify { email: String, code: String },
    Resend { email: String, channel: String },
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
            auth_error: Arc::new(Mutex::new(String::new())),
            pending: Arc::new(Mutex::new(None)),
            carnet: Arc::new(Mutex::new(CarnetState::Idle)),
        };
        if let (Ok(u), Ok(p)) = (std::env::var("ACADEMIE_USER"), std::env::var("ACADEMIE_PASS")) {
            s.spawn_auth(AuthCall::Login { login: u, password: p });
        }
        s
    }

    /// Déconnexion locale : oublie le jeton et les données de l'élève.
    pub fn logout(&self) {
        if let Ok(mut t) = self.token.lock() {
            *t = None;
        }
        if let Ok(mut u) = self.username.lock() {
            u.clear();
        }
        if let Ok(mut p) = self.syllabus_pct.lock() {
            *p = None;
        }
        if let Ok(mut s) = self.status.lock() {
            *s = AuthStatus::Idle;
        }
        if let Ok(mut c) = self.carnet.lock() {
            *c = CarnetState::Idle;
        }
    }

    /// Charge le carnet de vol (synthèse + vols) en tâche de fond.
    pub fn fetch_carnet(&self) {
        let Some(tok) = self.token.lock().ok().and_then(|t| t.clone()) else {
            return;
        };
        let (base, slot, syl) = (self.base.clone(), self.carnet.clone(), self.syllabus_pct.clone());
        if let Ok(mut c) = slot.lock() {
            *c = CarnetState::Loading;
        }
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(4)).build();
            let auth = format!("Bearer {tok}");
            let stats = agent
                .get(&format!("{base}/api/me/flights/stats"))
                .set("Authorization", &auth)
                .call()
                .ok()
                .and_then(|r| r.into_json::<FlightStatsDto>().ok());
            let flights = agent
                .get(&format!("{base}/api/me/flights"))
                .set("Authorization", &auth)
                .call()
                .ok()
                .and_then(|r| r.into_json::<Vec<FlightLogDto>>().ok());
            let state = match (stats, flights) {
                (Some(stats), Some(flights)) => CarnetState::Ready(CarnetData { stats, flights }),
                _ => CarnetState::Error,
            };
            if let Ok(mut c) = slot.lock() {
                *c = state;
            }
            if let Some(p) = fetch_syllabus_pct(&base, &tok) {
                if let Ok(mut sp) = syl.lock() {
                    *sp = Some(p);
                }
            }
        });
    }

    /// Instantané de l'état du carnet de vol.
    pub fn carnet(&self) -> CarnetState {
        self.carnet.lock().map(|c| c.clone()).unwrap_or(CarnetState::Idle)
    }

    /// Connexion par e-mail (ou identifiant technique).
    pub fn login(&self, login: &str, password: &str) {
        self.spawn_auth(AuthCall::Login { login: login.trim().to_string(), password: password.to_string() });
    }

    /// Création de compte : le serveur envoie un code (e-mail ou SMS).
    pub fn register(&self, data: RegisterData) {
        self.spawn_auth(AuthCall::Register(data));
    }

    /// Confirme le compte avec le code reçu ; connecte l'élève si c'est bon.
    pub fn verify(&self, email: &str, code: &str) {
        self.spawn_auth(AuthCall::Verify { email: email.to_string(), code: code.to_string() });
    }

    /// Demande un nouveau code (« EMAIL » ou « SMS »).
    pub fn resend(&self, email: &str, channel: &str) {
        self.spawn_auth(AuthCall::Resend { email: email.to_string(), channel: channel.to_string() });
    }

    /// État de la dernière demande d'authentification.
    pub fn auth_status(&self) -> AuthStatus {
        self.status.lock().map(|s| *s).unwrap_or(AuthStatus::Idle)
    }

    /// Dernier message du serveur (erreur, ou information après un envoi de code).
    pub fn auth_message(&self) -> String {
        self.auth_error.lock().map(|e| e.clone()).unwrap_or_default()
    }

    /// Compte en attente de confirmation, s'il y en a un.
    pub fn pending(&self) -> Option<PendingInfo> {
        self.pending.lock().ok().and_then(|p| p.clone())
    }

    /// Prépare la page de confirmation pour un e-mail donné (compte non confirmé).
    pub fn set_pending_email(&self, email: &str) {
        if let Ok(mut p) = self.pending.lock() {
            let keep = p.as_ref().is_some_and(|x| x.email.eq_ignore_ascii_case(email));
            if !keep {
                *p = Some(PendingInfo { email: email.to_string(), channel: "EMAIL".into(), destination: String::new() });
            }
        }
    }

    fn spawn_auth(&self, call: AuthCall) {
        let base = self.base.clone();
        let (token, uname, syl, status, msg, pending) = (
            self.token.clone(),
            self.username.clone(),
            self.syllabus_pct.clone(),
            self.status.clone(),
            self.auth_error.clone(),
            self.pending.clone(),
        );
        let set_status = move |st: AuthStatus, text: String| {
            if let Ok(mut m) = msg.lock() {
                *m = text;
            }
            if let Ok(mut s) = status.lock() {
                *s = st;
            }
        };
        set_status(AuthStatus::Pending, String::new());
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(8)).build();
            // Connexion réussie : mémorise le jeton, le nom et l'avancement.
            let logged_in = |a: AuthResp| {
                let name = a.display_name.or(a.username).unwrap_or_default();
                if let Ok(mut t) = token.lock() {
                    *t = Some(a.token.clone());
                }
                if let Ok(mut u) = uname.lock() {
                    *u = name;
                }
                if let Ok(mut p) = pending.lock() {
                    *p = None;
                }
                if let Some(p) = fetch_syllabus_pct(&base, &a.token) {
                    if let Ok(mut sp) = syl.lock() {
                        *sp = Some(p);
                    }
                }
            };
            let code_sent = |r: PendingResp| {
                if let Ok(mut p) = pending.lock() {
                    *p = Some(PendingInfo {
                        email: r.email,
                        channel: r.channel.unwrap_or_else(|| "EMAIL".into()),
                        destination: r.destination,
                    });
                }
                r.message
            };
            match call {
                AuthCall::Login { login, password } => {
                    let body = serde_json_body(&[("username", &login), ("password", &password)]);
                    match post_json::<AuthResp>(&agent, &format!("{base}/api/auth/login"), &body) {
                        Ok(a) => {
                            logged_in(a);
                            set_status(AuthStatus::Ok, String::new());
                        }
                        Err((403, m)) => {
                            if let Ok(mut p) = pending.lock() {
                                *p = Some(PendingInfo { email: login, channel: "EMAIL".into(), destination: String::new() });
                            }
                            set_status(AuthStatus::NeedsVerification, m);
                        }
                        Err((_, m)) => set_status(AuthStatus::Failed, m),
                    }
                }
                AuthCall::Register(data) => {
                    match post_json::<PendingResp>(&agent, &format!("{base}/api/auth/register"), &data) {
                        Ok(r) => {
                            let m = code_sent(r);
                            set_status(AuthStatus::CodeSent, m);
                        }
                        Err((_, m)) => set_status(AuthStatus::Failed, m),
                    }
                }
                AuthCall::Verify { email, code } => {
                    let body = serde_json_body(&[("email", &email), ("code", &code)]);
                    match post_json::<AuthResp>(&agent, &format!("{base}/api/auth/verify"), &body) {
                        Ok(a) => {
                            logged_in(a);
                            set_status(AuthStatus::Ok, String::new());
                        }
                        Err((_, m)) => set_status(AuthStatus::Failed, m),
                    }
                }
                AuthCall::Resend { email, channel } => {
                    let body = serde_json_body(&[("email", &email), ("channel", &channel)]);
                    match post_json::<PendingResp>(&agent, &format!("{base}/api/auth/resend"), &body) {
                        Ok(r) => {
                            let m = code_sent(r);
                            set_status(AuthStatus::CodeSent, m);
                        }
                        Err((_, m)) => set_status(AuthStatus::Failed, m),
                    }
                }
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

/// Petit objet JSON de chaînes (évite une dépendance directe à serde_json).
fn serde_json_body(pairs: &[(&'static str, &String)]) -> std::collections::BTreeMap<&'static str, String> {
    pairs.iter().map(|(k, v)| (*k, (*v).clone())).collect()
}

/// POST JSON. Erreur = (code HTTP, message à afficher) ; code 0 si injoignable.
fn post_json<T: serde::de::DeserializeOwned>(
    agent: &ureq::Agent,
    url: &str,
    body: &impl Serialize,
) -> Result<T, (u16, String)> {
    match agent.post(url).send_json(body) {
        Ok(resp) => resp.into_json::<T>().map_err(|_| (0, "Réponse du serveur illisible.".to_string())),
        Err(ureq::Error::Status(code, resp)) => {
            let msg = resp
                .into_json::<ErrBody>()
                .ok()
                .and_then(|b| b.message)
                .filter(|m| !m.trim().is_empty())
                .unwrap_or_else(|| format!("Le serveur a refusé la demande (code {code})."));
            Err((code, msg))
        }
        Err(_) => Err((0, "Serveur injoignable — vous pouvez continuer en invité.".into())),
    }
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
