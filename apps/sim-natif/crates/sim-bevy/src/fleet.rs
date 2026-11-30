//! Flotte : les avions disponibles, lus dans des fichiers `avion.toml`
//! (format dans `fdm/src/fichier.rs`).
//!
//! Sources, dans l'ordre (un avion de même code remplace le précédent) :
//!   1. les avions intégrés au jeu (copie embarquée de `assets/aircraft/`) ;
//!   2. `assets/aircraft/` du dépôt (développement) ou à côté de l'exécutable ;
//!   3. `%APPDATA%/academie-pilotage/avions/` : avions ajoutés par le joueur.
//!
//! Ajouter un avion = déposer un dossier `<CODE>/avion.toml` : aucune ligne de Rust.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use bevy::log::{info, warn};
use fdm::{Aircraft, AircraftDef};

/// Flotte de l'Académie : uniquement les avions de la marque maison Diam's
/// (aucune licence de constructeur à payer). Le code interne « C172 » est
/// gardé pour la compatibilité des carrières enregistrées.
const EMBARQUES: &[(&str, &str)] = &[
    ("C172", include_str!("../../../assets/aircraft/C172/avion.toml")),
];

/// Avions de constructeurs tiers (noms déposés, modèle 3D sous licence) :
/// gardés dans le dépôt pour les tests du moteur de vol, mais jamais proposés
/// au joueur.
const HORS_FLOTTE: &[&str] = &["PA28", "DA40", "C421"];

static FLOTTE: OnceLock<Vec<AircraftDef>> = OnceLock::new();

fn ajouter(flotte: &mut Vec<AircraftDef>, def: AircraftDef) {
    match flotte.iter_mut().find(|d| d.code.eq_ignore_ascii_case(&def.code)) {
        Some(d) => *d = def,
        None => flotte.push(def),
    }
}

/// Lit tous les `*/avion.toml` d'un dossier.
fn lire_dossier(dir: &Path, flotte: &mut Vec<AircraftDef>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path().join("avion.toml")).filter(|p| p.is_file()).collect();
    paths.sort();
    for p in paths {
        match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Aircraft::from_toml(&t)) {
            Ok(def) => ajouter(flotte, def),
            Err(e) => warn!("avion ignoré ({}) : {e}", p.display()),
        }
    }
}

fn charger() -> Vec<AircraftDef> {
    let mut flotte = Vec::new();
    for (code, text) in EMBARQUES {
        match Aircraft::from_toml(text) {
            Ok(def) => ajouter(&mut flotte, def),
            Err(e) => warn!("avion intégré {code} invalide : {e}"),
        }
    }
    // Avions livrés (même dossier que les autres fichiers du jeu), puis ceux
    // ajoutés par le joueur.
    let dirs = [asset_root().join("aircraft"), crate::career::data_dir().join("avions")];
    for d in dirs {
        lire_dossier(&d, &mut flotte);
    }
    info!("flotte : {}", flotte.iter().map(|d| d.code.as_str()).collect::<Vec<_>>().join(", "));
    flotte
}

/// Tous les avions disponibles.
pub(crate) fn flotte() -> &'static [AircraftDef] {
    FLOTTE.get_or_init(charger)
}

/// Paramètres de vol d'un avion par son code (le premier de la flotte si inconnu).
pub(crate) fn aircraft(code: &str) -> Aircraft {
    let f = flotte();
    f.iter()
        .find(|d| d.code.eq_ignore_ascii_case(code))
        .or_else(|| f.first())
        .map(|d| d.aircraft.clone())
        .unwrap_or_else(Aircraft::cessna_172)
}

/// Code montré au joueur : le PI 01 garde en interne le code historique « C172 »
/// (carrières enregistrées), mais on n'affiche jamais une désignation de constructeur.
pub(crate) fn code_affiche(code: &str) -> &str {
    if code.eq_ignore_ascii_case("C172") { "PI01" } else { code }
}

/// (nom affiché, code) de chaque avion, pour les listes de choix.
pub(crate) fn liste() -> Vec<(String, String)> {
    flotte()
        .iter()
        .filter(|d| !HORS_FLOTTE.iter().any(|c| d.code.eq_ignore_ascii_case(c)))
        .map(|d| (d.nom.clone(), d.code.clone()))
        .collect()
}

// ---------------------------------------------------------------------------
// Modèles 3D (`modele.toml` à côté de `avion.toml`) — rendu seulement : `fdm`
// n'en sait rien.
// ---------------------------------------------------------------------------
/// Racine des ressources chargées par Bevy (`assets/` du simulateur) : celle du
/// dépôt en développement, sinon le dossier `assets` à côté de l'exécutable.
pub(crate) fn asset_root() -> PathBuf {
    // Jeu installé : le dossier `assets` posé à côté du programme passe en
    // premier (sinon, sur la machine de développement, une copie distribuée
    // irait lire les fichiers du dépôt, y compris `dev-only`).
    let a_cote = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("assets")));
    if let Some(d) = a_cote.filter(|d| d.is_dir()) {
        return d;
    }
    let dev = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
    if dev.is_dir() {
        return dev.canonicalize().unwrap_or(dev);
    }
    PathBuf::from("assets")
}

/// Description du modèle 3D d'un avion et de la façon de le poser.
#[derive(serde::Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct ModelSpec {
    /// glTF, chemin relatif à `asset_root()`.
    pub(crate) fichier: String,
    #[serde(default = "un")]
    pub(crate) echelle: f32,
    /// Rotations (°) autour de X, Y, Z pour mettre le nez sur −Z et le haut sur +Y.
    #[serde(default)]
    pub(crate) rotation_deg: [f32; 3],
    /// Décalage (m) pour que le centre de gravité du jeu tombe au bon endroit.
    #[serde(default)]
    pub(crate) decalage_m: [f32; 3],
    /// Faux = licence non commerciale : jamais dans une version distribuée.
    pub(crate) distribuable: bool,
    #[serde(default)]
    pub(crate) credit: String,
    #[serde(default)]
    pub(crate) feux: Option<Feux>,
    #[serde(default)]
    pub(crate) animation: Option<Animation>,
}

fn un() -> f32 {
    1.0
}

/// Positions des feux de navigation (repère avion du jeu, m).
#[derive(serde::Deserialize, Clone, Copy, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Feux {
    pub(crate) gauche: [f32; 3],
    pub(crate) droite: [f32; 3],
    pub(crate) queue: [f32; 3],
    pub(crate) balise: [f32; 3],
}

/// Noms des nœuds glTF à animer.
#[derive(serde::Deserialize, Clone, Debug, Default)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Animation {
    pub(crate) aileron_gauche: Option<String>,
    pub(crate) aileron_droit: Option<String>,
    pub(crate) profondeur: Vec<String>,
    pub(crate) direction: Option<String>,
    pub(crate) helice: Option<String>,
    pub(crate) helice_lente: Option<String>,
    pub(crate) helice_rapide: Option<String>,
}

/// `modele.toml` d'un avion : celui de `assets/dev-only/aircraft/<CODE>/` s'il
/// existe (modèle de travail, ex. généré par IA, jamais versionné), sinon celui
/// du dépôt.
fn chemin_modele(code: &str) -> PathBuf {
    let code = code.to_ascii_uppercase();
    let dev = asset_root().join("dev-only").join("aircraft").join(&code).join("modele.toml");
    if dev.is_file() {
        return dev;
    }
    asset_root().join("aircraft").join(code).join("modele.toml")
}

/// Modèle 3D d'un avion, s'il est décrit ET présent sur le disque.
pub(crate) fn modele(code: &str) -> Option<ModelSpec> {
    let path = chemin_modele(code);
    let text = std::fs::read_to_string(&path).ok()?;
    let spec: ModelSpec = match toml::from_str(&text) {
        Ok(s) => s,
        Err(e) => {
            warn!("{} illisible : {e}", path.display());
            return None;
        }
    };
    if !asset_root().join(&spec.fichier).is_file() {
        info!("modèle 3D absent pour {code} ({}) : formes simples", spec.fichier);
        return None;
    }
    if !spec.distribuable {
        warn!("modèle 3D de {code} sous licence NON commerciale : développement uniquement ({})", spec.credit);
    }
    Some(spec)
}

/// Crédits des modèles 3D présents (écran Options), dans l'ordre de la flotte.
pub(crate) fn credits() -> Vec<String> {
    let mut c: Vec<String> =
        liste().iter().filter_map(|(_, code)| modele(code)).map(|m| m.credit).filter(|c| !c.is_empty()).collect();
    // Données géographiques de la région (obligatoire, licence ODbL).
    c.push("Fleuves, côte, aérodromes, bâtiments et routes : © contributeurs OpenStreetMap (ODbL 1.0)".into());
    c.push("Bâtiments absents d'OpenStreetMap : Google Open Buildings v3 (ODbL 1.0)".into());
    c.push("Sol vu du ciel : Contains modified Copernicus Sentinel data 2022–2026".into());
    c.push("Relief : Copernicus DEM GLO-90 © DLR e.V. 2010-2014 et © Airbus Defence and Space GmbH 2014-2018, fourni par COPERNICUS (Union européenne, ESA)".into());
    c.push("Aérodromes d'Afrique centrale : OurAirports (domaine public) · frontières et fleuves : Natural Earth (domaine public)".into());
    c.push("Personnages : pack « Ultimate Modular Men » de Quaternius (CC0)".into());
    c.push("Polices : Inter (The Inter Project Authors), Fira Mono (Mozilla Foundation, Telefonica), JetBrains Mono (JetBrains) — SIL Open Font License 1.1".into());
    c.push("Icônes : d'après Lucide (Lucide Contributors, Cole Bemis / Feather) — licence ISC".into());
    c.push("Moteur de jeu Bevy et bibliothèques Rust libres (MIT, Apache 2.0…) : liste et textes complets dans LICENCES-TIERCES.txt, à côté du jeu".into());
    c
}

/// Mention affichée dans le jeu (portail, Paramètres) et dans le LISEZMOI du paquet.
pub(crate) const AVERTISSEMENT: &str = "Logiciel de loisir et d'initiation : ce n'est pas un simulateur certifié et il ne remplace pas une formation dans un organisme agréé. Les heures de vol n'y comptent pour aucune licence (ANAC ou autre). Cartes, fréquences et procédures sont dessinées pour le jeu : ne jamais s'en servir pour un vol réel. Le jeu n'est ni associé à l'ANAC, à l'ASECNA ou à l'aéroport de Maya-Maya, ni approuvé par eux. Les avions Diam's PI 01 et PI 02 sont des créations originales.";

/// Version courte, sous la promesse du portail.
pub(crate) const AVERTISSEMENT_COURT: &str = "Logiciel d'initiation : ne remplace pas une formation agréée et ne compte pour aucune licence.";

/// Vrai si un modèle 3D est disponible pour cet avion (sans message dans le journal).
pub(crate) fn a_un_modele(code: &str) -> bool {
    let path = chemin_modele(code);
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| toml::from_str::<ModelSpec>(&t).ok())
        .is_some_and(|m| asset_root().join(m.fichier).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_sans_avions_hors_flotte() {
        let c = credits().join("\n");
        assert!(!c.contains("Cessna") && !c.contains("Piper") && !c.contains("Diamond DA40"), "{c}");
        assert!(c.contains("OpenStreetMap") && c.contains("LICENCES-TIERCES"));
        assert_eq!(code_affiche("C172"), "PI01");
        assert_eq!(code_affiche("PI02"), "PI02");
    }
}
