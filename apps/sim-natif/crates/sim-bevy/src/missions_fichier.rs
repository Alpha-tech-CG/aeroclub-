//! Vols encadrés décrits par fichiers : `assets/missions/<ordre>_<id>.toml`.
//!
//! Comme les avions (`avion.toml`), une mission n'est plus du code : un
//! instructeur peut en écrire une nouvelle (ou modifier un exercice) sans
//! recompiler. Les missions livrées sont intégrées au programme (elles
//! marchent même sans le dossier `assets`) ; celles du dossier
//! `%APPDATA%/academie-pilotage/missions/` s'ajoutent à la suite, ou
//! remplacent une mission livrée de même `id`.
//!
//! Format (voir `assets/missions/LISEZMOI.md`) :
//!
//! ```toml
//! id = "circuit"
//! ordre = 30
//! phase = "Circuit"
//! titre = "Tour de piste"
//! briefing = "…"
//! theorie = "Le circuit d'aérodrome"
//! cours = ["circuit-1"]
//! recompense_xp = 120
//! recompense_credits = 60
//! vent = { depuis = 140, kt = 12 }            # facultatif
//!
//! [[objectif]]
//! libelle = "Décoller"
//! type = "decoller"
//!
//! [[objectif]]
//! libelle = "Palier à 2 000 ft"
//! type = "palier"
//! alt = 2000
//! tol = 100
//! s = 20
//! ```

use serde::{Deserialize, Serialize};

use crate::career::{Mission, ObjKind, Objective};
use crate::radio::clairance as rc;

/// Clairances radio par leur nom dans les fichiers.
const CLAIRANCES: [(&str, u16); 10] = [
    ("roulage", rc::ROULAGE),
    ("decollage", rc::DECOLLAGE),
    ("vent_arriere", rc::VENT_ARRIERE),
    ("atterrissage", rc::ATTERRISSAGE),
    ("sortie_zone", rc::SORTIE_ZONE),
    ("retour", rc::RETOUR),
    ("mayday", rc::MAYDAY),
    ("remise_gaz", rc::REMISE_GAZ),
    ("attente_depart", rc::ATTENTE_DEPART),
    ("continuer", rc::CONTINUER),
];

/// Un exercice, tel qu'il s'écrit dans le fichier (`type = "…"` + ses valeurs).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ExerciceFichier {
    Decoller,
    /// Altitude à atteindre (ft, altimètre).
    Altitude { ft: f32 },
    /// Cap à prendre (°) ± tolérance.
    Cap { deg: f32, tol: f32 },
    Palier { alt: f32, tol: f32, s: f32 },
    Montee { kt: f32, tol: f32, s: f32 },
    Descente { kt: f32, tol: f32, s: f32 },
    Virage { incl: f32, tol: f32, tour: f32 },
    VolLent { kt: f32, tol: f32, s: f32 },
    Decrochage { perte: f32 },
    RemiseDeGaz { h: f32 },
    Plane { kt: f32, tol: f32, s: f32 },
    Survol { lat: f64, lon: f64, r: f32 },
    Ils { s: f32 },
    MoteurEnMarche,
    /// Clairances radio à obtenir (noms : roulage, decollage, vent_arriere…).
    Radio { clairances: Vec<String> },
    PointArret,
    /// S'éloigner du terrain (m).
    Eloignement { m: f32 },
    /// Se poser avec un taux de chute sous `taux_max` ft/min (termine la mission).
    Poser { taux_max: f32 },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct ObjectifFichier {
    pub(crate) libelle: String,
    #[serde(flatten)]
    pub(crate) exercice: ExerciceFichier,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct VentFichier {
    /// Provenance (°) et force (kt).
    pub(crate) depuis: f32,
    pub(crate) kt: f32,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct FinaleFichier {
    /// Distance au seuil 05 (m), hauteur (m), vitesse (kt).
    pub(crate) distance_m: f32,
    pub(crate) hauteur_m: f32,
    pub(crate) kt: f32,
}

/// Une mission, telle qu'elle s'écrit dans le fichier.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct MissionFichier {
    pub(crate) id: String,
    /// Place dans le programme (les missions sont triées par ordre croissant).
    pub(crate) ordre: u32,
    pub(crate) phase: String,
    pub(crate) titre: String,
    #[serde(default = "avion_code")]
    pub(crate) avion_code: String,
    #[serde(default = "avion_nom")]
    pub(crate) avion_nom: String,
    pub(crate) briefing: String,
    pub(crate) theorie: String,
    /// Leçons à valider avant le vol (codes du programme théorique).
    #[serde(default)]
    pub(crate) cours: Vec<String>,
    pub(crate) recompense_xp: u32,
    pub(crate) recompense_credits: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) vent: Option<VentFichier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) depart_finale: Option<FinaleFichier>,
    /// Panne moteur quand l'exercice n° `panne_a` (0 = le premier) commence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) panne_a: Option<usize>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) depart_parking: bool,
    /// Piste en service pendant le vol : "05" (défaut) ou "23".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) piste: Option<String>,
    #[serde(rename = "objectif")]
    pub(crate) objectifs: Vec<ObjectifFichier>,
}

fn avion_code() -> String {
    "C172".into()
}
fn avion_nom() -> String {
    "Diam's PI 01".into()
}

impl ExerciceFichier {
    fn vers_jeu(&self) -> Result<ObjKind, String> {
        use ExerciceFichier as E;
        Ok(match self.clone() {
            E::Decoller => ObjKind::Takeoff,
            E::Altitude { ft } => ObjKind::Altitude(ft),
            E::Cap { deg, tol } => ObjKind::Heading(deg, tol),
            E::Palier { alt, tol, s } => ObjKind::Palier { alt, tol, s },
            E::Montee { kt, tol, s } => ObjKind::Montee { kt, tol, s },
            E::Descente { kt, tol, s } => ObjKind::Descente { kt, tol, s },
            E::Virage { incl, tol, tour } => ObjKind::Virage { incl, tol, tour },
            E::VolLent { kt, tol, s } => ObjKind::VolLent { kt, tol, s },
            E::Decrochage { perte } => ObjKind::Decrochage { perte },
            E::RemiseDeGaz { h } => ObjKind::RemiseDeGaz { h },
            E::Plane { kt, tol, s } => ObjKind::Plane { kt, tol, s },
            E::Survol { lat, lon, r } => ObjKind::Survol { lat, lon, r },
            E::Ils { s } => ObjKind::Ils { s },
            E::MoteurEnMarche => ObjKind::MoteurEnMarche,
            E::Radio { clairances } => {
                let mut bits = 0u16;
                for c in &clairances {
                    let b = CLAIRANCES.iter().find(|(n, _)| n == c).ok_or_else(|| {
                        format!("clairance radio inconnue « {c} » (connues : {})", CLAIRANCES.map(|(n, _)| n).join(", "))
                    })?;
                    bits |= b.1;
                }
                ObjKind::Radio(bits)
            }
            E::PointArret => ObjKind::PointArret,
            E::Eloignement { m } => ObjKind::Eloignement(m),
            E::Poser { taux_max } => ObjKind::Land(taux_max),
        })
    }

    /// Exercice du jeu → forme fichier (outil d'export, tests).
    #[allow(dead_code)]
    pub(crate) fn depuis_jeu(k: ObjKind) -> Self {
        use ExerciceFichier as E;
        match k {
            ObjKind::Takeoff => E::Decoller,
            ObjKind::Altitude(ft) => E::Altitude { ft },
            ObjKind::Heading(deg, tol) => E::Cap { deg, tol },
            ObjKind::Palier { alt, tol, s } => E::Palier { alt, tol, s },
            ObjKind::Montee { kt, tol, s } => E::Montee { kt, tol, s },
            ObjKind::Descente { kt, tol, s } => E::Descente { kt, tol, s },
            ObjKind::Virage { incl, tol, tour } => E::Virage { incl, tol, tour },
            ObjKind::VolLent { kt, tol, s } => E::VolLent { kt, tol, s },
            ObjKind::Decrochage { perte } => E::Decrochage { perte },
            ObjKind::RemiseDeGaz { h } => E::RemiseDeGaz { h },
            ObjKind::Plane { kt, tol, s } => E::Plane { kt, tol, s },
            ObjKind::Survol { lat, lon, r } => E::Survol { lat, lon, r },
            ObjKind::Ils { s } => E::Ils { s },
            ObjKind::MoteurEnMarche => E::MoteurEnMarche,
            ObjKind::Radio(bits) => E::Radio { clairances: CLAIRANCES.iter().filter(|(_, b)| bits & b != 0).map(|(n, _)| n.to_string()).collect() },
            ObjKind::PointArret => E::PointArret,
            ObjKind::Eloignement(m) => E::Eloignement { m },
            ObjKind::Land(taux_max) => E::Poser { taux_max },
        }
    }
}

impl MissionFichier {
    /// Mission du jeu, après vérification (au moins un objectif, panne dans
    /// la liste, le dernier exercice est un poser).
    pub(crate) fn vers_jeu(&self) -> Result<Mission, String> {
        if self.objectifs.is_empty() {
            return Err("aucun objectif".into());
        }
        if !matches!(self.objectifs.last().map(|o| &o.exercice), Some(ExerciceFichier::Poser { .. })) {
            return Err("le dernier objectif doit être un poser (type = \"poser\")".into());
        }
        let piste = match self.piste.as_deref() {
            None | Some("05") => crate::aerodrome::Piste::P05,
            Some("23") => crate::aerodrome::Piste::P23,
            Some(p) => return Err(format!("piste « {p} » inconnue (\"05\" ou \"23\")")),
        };
        if piste == crate::aerodrome::Piste::P23 && self.objectifs.iter().any(|o| matches!(o.exercice, ExerciceFichier::Ils { .. })) {
            return Err("l'exercice ILS n'existe que sur la piste 05".into());
        }
        if self.panne_a.is_some_and(|i| i >= self.objectifs.len()) {
            return Err(format!("panne_a = {} : il n'y a que {} objectifs", self.panne_a.unwrap_or(0), self.objectifs.len()));
        }
        let objectives = self
            .objectifs
            .iter()
            .map(|o| Ok(Objective { label: o.libelle.clone(), kind: o.exercice.vers_jeu()? }))
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Mission {
            id: self.id.clone(),
            phase: self.phase.clone(),
            title: self.titre.clone(),
            aircraft_code: self.avion_code.clone(),
            aircraft_label: self.avion_nom.clone(),
            brief: self.briefing.clone(),
            theory: self.theorie.clone(),
            cours: self.cours.clone(),
            objectives,
            reward_xp: self.recompense_xp,
            reward_credits: self.recompense_credits,
            vent: self.vent.map(|v| (v.depuis, v.kt)),
            depart_finale: self.depart_finale.map(|f| (f.distance_m, f.hauteur_m, f.kt)),
            panne_a: self.panne_a,
            depart_parking: self.depart_parking,
            piste,
        })
    }

    /// Mission du jeu → forme fichier (outil d'export, tests).
    #[allow(dead_code)]
    pub(crate) fn depuis_jeu(m: &Mission, ordre: u32) -> Self {
        MissionFichier {
            id: m.id.clone(),
            ordre,
            phase: m.phase.clone(),
            titre: m.title.clone(),
            avion_code: m.aircraft_code.clone(),
            avion_nom: m.aircraft_label.clone(),
            briefing: m.brief.clone(),
            theorie: m.theory.clone(),
            cours: m.cours.clone(),
            recompense_xp: m.reward_xp,
            recompense_credits: m.reward_credits,
            vent: m.vent.map(|(depuis, kt)| VentFichier { depuis, kt }),
            depart_finale: m.depart_finale.map(|(distance_m, hauteur_m, kt)| FinaleFichier { distance_m, hauteur_m, kt }),
            panne_a: m.panne_a,
            depart_parking: m.depart_parking,
            piste: (m.piste != crate::aerodrome::Piste::P05).then(|| m.piste.numero().to_string()),
            objectifs: m.objectives.iter().map(|o| ObjectifFichier { libelle: o.label.clone(), exercice: ExerciceFichier::depuis_jeu(o.kind) }).collect(),
        }
    }
}

/// Lit une mission depuis le texte d'un fichier.
pub(crate) fn lire(texte: &str) -> Result<MissionFichier, String> {
    toml::from_str(texte).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erreurs_claires_et_aller_retour() {
        let base = r#"
id = "essai"
ordre = 500
phase = "Essai"
titre = "Mission d'essai"
briefing = "…"
theorie = "…"
recompense_xp = 10
recompense_credits = 5

[[objectif]]
libelle = "Radio"
type = "radio"
clairances = ["roulage", "decollage"]

[[objectif]]
libelle = "Se poser"
type = "poser"
taux_max = 400
"#;
        let m = lire(base).unwrap().vers_jeu().unwrap();
        assert_eq!(m.objectives[0].kind, ObjKind::Radio(rc::ROULAGE | rc::DECOLLAGE));
        assert_eq!(m.aircraft_code, "C172");
        let f = MissionFichier::depuis_jeu(&m, 500);
        assert_eq!(lire(&toml::to_string(&f).unwrap()).unwrap(), f);
        // Clairance mal écrite, faute de frappe dans une clé, mission sans poser.
        assert!(lire(&base.replace("\"decollage\"", "\"decolage\"")).unwrap().vers_jeu().err().unwrap().contains("decolage"));
        assert!(lire(&base.replace("recompense_xp", "recompence_xp")).is_err());
        // Piste : 23 acceptée, ILS refusé en 23, piste inconnue refusée.
        let p23 = base.replace("recompense_xp = 10", "recompense_xp = 10
piste = \"23\"");
        assert_eq!(lire(&p23).unwrap().vers_jeu().unwrap().piste, crate::aerodrome::Piste::P23);
        let ils = p23.replace("type = \"radio\"
clairances = [\"roulage\", \"decollage\"]", "type = \"ils\"
s = 10");
        assert!(lire(&ils).unwrap().vers_jeu().err().unwrap().contains("ILS"));
        assert!(lire(&base.replace("recompense_xp = 10", "recompense_xp = 10
piste = \"18\"")).unwrap().vers_jeu().is_err());
        assert!(lire(&base.replace("type = \"poser\"
taux_max = 400", "type = \"decoller\"")).unwrap().vers_jeu().is_err());
    }
}
