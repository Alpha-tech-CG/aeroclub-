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
use serde::Deserialize;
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

    BackendStatus::Online(CatalogData { aircraft, scenarios, latest_asset_version })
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

/// Plugin : démarre la requête au lancement et surveille la réponse.
pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Backend::start())
            .add_systems(Update, poll_backend);
    }
}
