//! Voix ElevenLabs pour tout le jeu : instructeur en vol, professeur de la
//! salle de cours et contrôleur aérien (avec l'effet radio).
//!
//! **Configuration** (rien n'est écrit dans le code) — au choix :
//! - variables d'environnement `ELEVENLABS_API_KEY` et `ELEVENLABS_VOICE_ID`
//!   (et, facultatif, `ELEVENLABS_MODEL`) ;
//! - fichier `%APPDATA%\academie-pilotage\voix.toml` :
//!   ```toml
//!   cle_api = "…"            # clé API ElevenLabs du compte
//!   voix_id = "…"            # « Voice ID » de la voix choisie
//!   modele = "eleven_multilingual_v2"   # facultatif
//!   ```
//!
//! Chaque phrase est demandée à l'API (sortie PCM 22 kHz) puis gardée dans un
//! cache disque (`%APPDATA%\academie-pilotage\voix_cache\`) : une phrase déjà
//! entendue ne coûte plus rien et marche sans Internet. Sans configuration,
//! ou dès qu'une requête échoue (pas d'Internet, quota), on revient aux voix
//! Windows (Hortense pour l'instructeur et le professeur, Paul pour la Tour).

use std::io::Read as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use bevy::audio::{PlaybackMode, Volume};
use bevy::prelude::*;

use crate::voix_radio::{effet_radio, SonRadio};

/// Qui parle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Canal {
    Instructeur,
    Cours,
    Radio,
}

impl Canal {
    fn i(self) -> usize {
        self as usize
    }
}

const SR: u32 = 22_050;

#[derive(Clone)]
struct Config {
    cle: String,
    voix: String,
    modele: String,
}

fn config() -> Option<Config> {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    if let (Some(cle), Some(voix)) = (env("ELEVENLABS_API_KEY"), env("ELEVENLABS_VOICE_ID")) {
        return Some(Config { cle, voix, modele: env("ELEVENLABS_MODEL").unwrap_or_else(|| "eleven_multilingual_v2".into()) });
    }
    #[derive(serde::Deserialize)]
    struct Fichier {
        cle_api: String,
        voix_id: String,
        modele: Option<String>,
    }
    let texte = std::fs::read_to_string(crate::career::data_dir().join("voix.toml")).ok()?;
    let f: Fichier = toml::from_str(&texte).map_err(|e| warn!("voix.toml illisible : {e}")).ok()?;
    if f.cle_api.trim().is_empty() || f.voix_id.trim().is_empty() {
        return None;
    }
    Some(Config { cle: f.cle_api.trim().into(), voix: f.voix_id.trim().into(), modele: f.modele.unwrap_or_else(|| "eleven_multilingual_v2".into()) })
}

struct Demande {
    canal: Canal,
    id: u64,
    texte: String,
}

struct Reponse {
    canal: Canal,
    id: u64,
    ech: Vec<f32>,
}

struct Service {
    tx: Mutex<Sender<Demande>>,
    rx: Mutex<Receiver<Reponse>>,
}

static SERVICE: OnceLock<Option<Service>> = OnceLock::new();
/// Mis à faux dès qu'une requête échoue : on repasse aux voix Windows.
static EN_LIGNE: AtomicBool = AtomicBool::new(true);
/// Numéro de la dernière phrase de chaque canal (une nouvelle coupe l'ancienne).
static GENERATION: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];
/// Phrases demandées et pas encore jouées, par canal.
static ATTENTE: [AtomicU32; 3] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];
/// Un son est en cours de lecture, par canal.
static JOUE: [AtomicBool; 3] = [AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false)];

fn service() -> Option<&'static Service> {
    SERVICE
        .get_or_init(|| {
            if std::env::var("ACADEMIE_VOIX").as_deref() == Ok("0") {
                return None;
            }
            let cfg = config()?;
            info!("voix ElevenLabs : activée (voix {}, modèle {})", cfg.voix, cfg.modele);
            let (tx, rx_dem) = channel::<Demande>();
            let (tx_rep, rx) = channel::<Reponse>();
            std::thread::spawn(move || travailler(cfg, rx_dem, tx_rep));
            Some(Service { tx: Mutex::new(tx), rx: Mutex::new(rx) })
        })
        .as_ref()
}

/// Fait dire `texte` sur `canal` avec la voix ElevenLabs. Renvoie `false` si
/// elle n'est pas disponible : l'appelant utilise alors la voix Windows.
/// Un texte vide coupe la voix du canal.
pub(crate) fn dire(canal: Canal, texte: &str) -> bool {
    if !EN_LIGNE.load(Ordering::Relaxed) {
        return false;
    }
    let Some(s) = service() else { return false };
    let id = GENERATION[canal.i()].fetch_add(1, Ordering::Relaxed) + 1;
    let texte = texte.split_whitespace().collect::<Vec<_>>().join(" ");
    if texte.is_empty() {
        return true;
    }
    ATTENTE[canal.i()].fetch_add(1, Ordering::Relaxed);
    if let Ok(tx) = s.tx.lock() {
        let _ = tx.send(Demande { canal, id, texte });
    }
    true
}

/// Voix Windows (SAPI) de l'instructeur : elle parle dans un processus à part
/// qui ne dit pas quand il a fini ; on retient l'heure de fin estimée.
static FIN_WINDOWS_MS: AtomicU64 = AtomicU64::new(0);

fn horloge_ms() -> u64 {
    static DEBUT: OnceLock<std::time::Instant> = OnceLock::new();
    DEBUT.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

/// Durée de lecture estimée (s) d'une phrase par la voix Windows française
/// (débit +1 : environ 15 caractères par seconde, plus une respiration).
pub(crate) fn duree_windows(texte: &str) -> f32 {
    texte.chars().count() as f32 / 15.0 + 0.5
}

/// L'instructeur commence une phrase avec la voix Windows (la nouvelle coupe
/// l'ancienne : la fin estimée est remplacée).
pub(crate) fn instructeur_windows_dit(texte: &str) {
    let fin = horloge_ms() + (duree_windows(texte) * 1000.0) as u64;
    info!("instructeur (voix Windows) : {:.1} s", duree_windows(texte));
    FIN_WINDOWS_MS.store(fin, Ordering::Relaxed);
}

/// Fin (estimée à la milliseconde près : durée du son) du message radio en cours.
static FIN_RADIO_MS: AtomicU64 = AtomicU64::new(0);

/// Un message radio de `secondes` commence.
pub(crate) fn radio_commence(secondes: f32) {
    FIN_RADIO_MS.store(horloge_ms() + (secondes * 1000.0) as u64, Ordering::Relaxed);
}

/// Vrai tant que la radio parle (voix Windows ou ElevenLabs).
pub(crate) fn radio_parle() -> bool {
    parle(Canal::Radio) || horloge_ms() < FIN_RADIO_MS.load(Ordering::Relaxed)
}

/// Vrai tant que l'instructeur parle, quelle que soit sa voix.
pub(crate) fn instructeur_parle() -> bool {
    parle(Canal::Instructeur) || horloge_ms() < FIN_WINDOWS_MS.load(Ordering::Relaxed)
}

/// Vrai tant que la voix ElevenLabs parle (ou va parler) sur ce canal.
pub(crate) fn parle(canal: Canal) -> bool {
    EN_LIGNE.load(Ordering::Relaxed)
        && SERVICE.get().is_some_and(|s| s.is_some())
        && (ATTENTE[canal.i()].load(Ordering::Relaxed) > 0 || JOUE[canal.i()].load(Ordering::Relaxed))
}

/// Empreinte FNV-1a 64 bits (stable d'une version de Rust à l'autre) : nom
/// du fichier de cache.
pub(crate) fn empreinte(texte: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in texte.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn dossier_cache() -> PathBuf {
    crate::career::data_dir().join("voix_cache")
}

/// Thread de travail : cache disque, sinon requête à l'API.
fn travailler(cfg: Config, rx: Receiver<Demande>, tx: Sender<Reponse>) {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).build();
    let _ = std::fs::create_dir_all(dossier_cache());
    for d in rx {
        let fini = |tx: &Sender<Reponse>, ech: Vec<f32>| {
            let _ = tx.send(Reponse { canal: d.canal, id: d.id, ech });
        };
        // Phrase déjà remplacée par une plus récente (diapo passée…) : inutile.
        if d.id < GENERATION[d.canal.i()].load(Ordering::Relaxed) {
            fini(&tx, Vec::new());
            continue;
        }
        let cle_cache = dossier_cache().join(format!("{:016x}.pcm", empreinte(&format!("{}|{}|{}", cfg.voix, cfg.modele, d.texte))));
        let octets = match std::fs::read(&cle_cache) {
            Ok(b) => Some(b),
            Err(_) => {
                let url = format!("https://api.elevenlabs.io/v1/text-to-speech/{}?output_format=pcm_22050", cfg.voix);
                let corps = serde_json::json!({ "text": d.texte, "model_id": cfg.modele, "language_code": "fr" });
                match agent.post(&url).set("xi-api-key", &cfg.cle).set("Accept", "audio/pcm").send_json(corps) {
                    Ok(r) => {
                        let mut b = Vec::new();
                        if r.into_reader().read_to_end(&mut b).is_ok() && b.len() > 100 {
                            let _ = std::fs::write(&cle_cache, &b);
                            Some(b)
                        } else {
                            None
                        }
                    }
                    Err(ureq::Error::Status(code, r)) => {
                        // Le message d'erreur de l'API (quota, clé refusée…) aide au diagnostic.
                        let msg = r.into_string().unwrap_or_default();
                        warn!("voix ElevenLabs : erreur {code} — {} ; retour aux voix Windows", msg.chars().take(200).collect::<String>());
                        None
                    }
                    Err(e) => {
                        warn!("voix ElevenLabs : injoignable ({e}) ; retour aux voix Windows");
                        None
                    }
                }
            }
        };
        match octets {
            Some(b) => fini(&tx, b.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32_768.0).collect()),
            None => {
                EN_LIGNE.store(false, Ordering::Relaxed);
                fini(&tx, Vec::new());
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Lecture dans le jeu.
// ---------------------------------------------------------------------------
pub(crate) struct VoixPlugin;

impl Plugin for VoixPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lectures>().add_systems(Update, jouer);
    }
}

/// Son en cours par canal : entité et n° de phrase.
#[derive(Resource, Default)]
struct Lectures([Option<(Entity, u64)>; 3]);

fn jouer(
    mut commands: Commands,
    mut lectures: ResMut<Lectures>,
    opts: Res<crate::pages::GameOptions>,
    mut sons: ResMut<Assets<SonRadio>>,
    existe: Query<(), With<AudioPlayer<SonRadio>>>,
) {
    let Some(Some(s)) = SERVICE.get() else { return };
    // Une phrase plus récente a été demandée : la précédente se tait.
    for c in [Canal::Instructeur, Canal::Cours, Canal::Radio] {
        if let Some((e, id)) = lectures.0[c.i()] {
            let perimee = id < GENERATION[c.i()].load(Ordering::Relaxed);
            if perimee || existe.get(e).is_err() {
                if perimee {
                    if let Some(mut ec) = commands.get_entity(e) {
                        ec.despawn();
                    }
                }
                lectures.0[c.i()] = None;
            }
        }
        JOUE[c.i()].store(lectures.0[c.i()].is_some(), Ordering::Relaxed);
    }
    let Ok(rx) = s.rx.lock() else { return };
    while let Ok(r) = rx.try_recv() {
        let a = &ATTENTE[r.canal.i()];
        if a.load(Ordering::Relaxed) > 0 {
            a.fetch_sub(1, Ordering::Relaxed);
        }
        if r.ech.is_empty() || r.id < GENERATION[r.canal.i()].load(Ordering::Relaxed) {
            continue;
        }
        let ech = if r.canal == Canal::Radio { effet_radio(&r.ech, SR) } else { r.ech };
        let volume = if opts.sound_on { 1.0 } else { 0.0 };
        let e = commands
            .spawn((AudioPlayer(sons.add(SonRadio::nouveau(SR, Arc::new(ech)))), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::new(volume), ..default() }))
            .id();
        lectures.0[r.canal.i()] = Some((e, r.id));
        JOUE[r.canal.i()].store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instructeur_windows_occupe_le_temps_de_sa_phrase() {
        assert!((duree_windows("Belle montée, bien stable. Continue comme ça.") - 3.5).abs() < 0.3);
        instructeur_windows_dit("Une phrase assez longue pour durer plusieurs secondes.");
        assert!(instructeur_parle());
    }

    #[test]
    fn empreinte_stable() {
        // Valeurs de référence FNV-1a : le cache reste valable d'une version à l'autre.
        assert_eq!(empreinte(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(empreinte("a"), 0xaf63_dc4c_8601_ec8c);
        assert_ne!(empreinte("piste 05"), empreinte("piste 23"));
    }
}
