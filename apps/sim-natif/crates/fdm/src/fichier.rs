//! Avions décrits par fichiers (`avion.toml`).
//!
//! Comme les `flight_model.cfg` / `engines.cfg` de MSFS (voir
//! `docs/etude-msfs2020.md` §2.2), un avion n'est plus du code : c'est un
//! fichier texte lisible, rangé dans `assets/aircraft/<CODE>/avion.toml`.
//! Ajouter ou régler un avion ne demande aucune ligne de Rust.
//!
//! Toutes les grandeurs sont en unités SI (kg, m, m², N, m/s, rad), comme dans
//! le reste de `fdm`. Les coefficients sont des dérivées de stabilité
//! adimensionnelles (voir la documentation de [`Aircraft`]).
//!
//! Chaque section refuse les clés inconnues : une faute de frappe dans un
//! fichier donne une erreur claire au lieu d'être ignorée en silence.

use glam::Vec3;
use serde::Deserialize;

use crate::Aircraft;

/// Un avion lu depuis un fichier : identité + paramètres physiques.
#[derive(Clone, Debug)]
pub struct AircraftDef {
    /// Code court (catalogue, carnet de vol), ex. « C172 ».
    pub code: String,
    /// Nom affiché, ex. « Cessna 172 Skyhawk ».
    pub nom: String,
    pub aircraft: Aircraft,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fichier {
    identite: Identite,
    masse: Masse,
    geometrie: Geometrie,
    portance: Portance,
    trainee: Trainee,
    lateral: Lateral,
    tangage: Tangage,
    roulis: Roulis,
    lacet: Lacet,
    moteur: Moteur,
    volets: Volets,
    train: Train,
    carburant: Carburant,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Identite {
    code: String,
    nom: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Masse {
    masse_kg: f32,
    ixx: f32,
    iyy: f32,
    izz: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Geometrie {
    surface_alaire_m2: f32,
    envergure_m: f32,
    corde_m: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Portance {
    cl0: f32,
    cl_alpha: f32,
    cl_q: f32,
    cl_de: f32,
    incidence_decrochage_rad: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trainee {
    cd0: f32,
    k: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lateral {
    cy_beta: f32,
    cy_dr: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tangage {
    cm0: f32,
    cm_alpha: f32,
    cm_q: f32,
    cm_de: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Roulis {
    clb: f32,
    clp: f32,
    cl_da: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lacet {
    cnb: f32,
    cnr: f32,
    cn_dr: f32,
    cn_da: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Moteur {
    poussee_max_n: f32,
    vitesse_poussee_nulle_ms: f32,
    /// Exposant de la courbe de poussée (1 = droite, ≈ 3 = hélice à pas fixe).
    #[serde(default = "exposant_defaut")]
    exposant_poussee: f32,
    /// Surface totale du (des) disque(s) d'hélice (m²) : π·(Ø/2)² par hélice.
    #[serde(default = "disque_defaut")]
    surface_disque_helice_m2: f32,
    /// Coefficient de traînée de l'hélice en moulinet (≈ 0,15 pour un pas fixe).
    #[serde(default = "moulinet_defaut")]
    trainee_moulinet: f32,
}

fn disque_defaut() -> f32 {
    2.84
}

fn exposant_defaut() -> f32 {
    1.0
}

fn moulinet_defaut() -> f32 {
    0.15
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Volets {
    gain_cl: f32,
    gain_cd: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Train {
    /// Points de contact [x avant, y droite, z bas] (m, repère avion) :
    /// roulette de nez, principal gauche, principal droit.
    points: [[f32; 3]; 3],
    raideur_n_m: f32,
    amortissement_ns_m: f32,
    frottement_roulement: f32,
    frottement_freinage: f32,
    frottement_lateral: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Carburant {
    capacite_l: f32,
    consommation_plein_gaz_lph: f32,
}

impl Aircraft {
    /// Lit un avion depuis le texte d'un fichier `avion.toml`.
    pub fn from_toml(text: &str) -> Result<AircraftDef, String> {
        let f: Fichier = toml::from_str(text).map_err(|e| e.to_string())?;
        let p = |v: [f32; 3]| Vec3::new(v[0], v[1], v[2]);
        let aircraft = Aircraft {
            mass: f.masse.masse_kg,
            wing_area: f.geometrie.surface_alaire_m2,
            wing_span: f.geometrie.envergure_m,
            chord: f.geometrie.corde_m,
            ixx: f.masse.ixx,
            iyy: f.masse.iyy,
            izz: f.masse.izz,
            cl0: f.portance.cl0,
            cl_alpha: f.portance.cl_alpha,
            cl_q: f.portance.cl_q,
            cl_de: f.portance.cl_de,
            alpha_stall: f.portance.incidence_decrochage_rad,
            cd0: f.trainee.cd0,
            k: f.trainee.k,
            cy_beta: f.lateral.cy_beta,
            cy_dr: f.lateral.cy_dr,
            cm0: f.tangage.cm0,
            cm_alpha: f.tangage.cm_alpha,
            cm_q: f.tangage.cm_q,
            cm_de: f.tangage.cm_de,
            clb: f.roulis.clb,
            clp: f.roulis.clp,
            cl_da: f.roulis.cl_da,
            cnb: f.lacet.cnb,
            cnr: f.lacet.cnr,
            cn_dr: f.lacet.cn_dr,
            cn_da: f.lacet.cn_da,
            thrust_max: f.moteur.poussee_max_n,
            thrust_v0: f.moteur.vitesse_poussee_nulle_ms,
            thrust_exp: f.moteur.exposant_poussee,
            prop_disk_area: f.moteur.surface_disque_helice_m2,
            windmill_cd: f.moteur.trainee_moulinet,
            flap_cl: f.volets.gain_cl,
            flap_cd: f.volets.gain_cd,
            gear: [p(f.train.points[0]), p(f.train.points[1]), p(f.train.points[2])],
            gear_k: f.train.raideur_n_m,
            gear_c: f.train.amortissement_ns_m,
            mu_roll: f.train.frottement_roulement,
            mu_brake: f.train.frottement_freinage,
            mu_side: f.train.frottement_lateral,
            fuel_capacity_l: f.carburant.capacite_l,
            fuel_burn_lph: f.carburant.consommation_plein_gaz_lph,
        };
        aircraft.validate()?;
        Ok(AircraftDef { code: f.identite.code, nom: f.identite.nom, aircraft })
    }

    /// Contrôles de cohérence physique (masses et surfaces positives, stabilité).
    pub fn validate(&self) -> Result<(), String> {
        let positive = [
            ("masse_kg", self.mass),
            ("surface_alaire_m2", self.wing_area),
            ("envergure_m", self.wing_span),
            ("corde_m", self.chord),
            ("ixx", self.ixx),
            ("iyy", self.iyy),
            ("izz", self.izz),
            ("poussee_max_n", self.thrust_max),
            ("vitesse_poussee_nulle_ms", self.thrust_v0),
            ("exposant_poussee", self.thrust_exp),
            ("raideur_n_m", self.gear_k),
            ("capacite_l", self.fuel_capacity_l),
        ];
        for (name, v) in positive {
            if !(v > 0.0 && v.is_finite()) {
                return Err(format!("{name} doit être un nombre positif (lu : {v})"));
            }
        }
        if self.cm_alpha >= 0.0 {
            return Err(format!("cm_alpha doit être négatif (avion stable en tangage), lu : {}", self.cm_alpha));
        }
        if !(0.05..0.6).contains(&self.alpha_stall) {
            return Err(format!("incidence_decrochage_rad hors plage (0,05 à 0,6 rad) : {}", self.alpha_stall));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const C172: &str = include_str!("../../../assets/aircraft/C172/avion.toml");
    const PA28: &str = include_str!("../../../assets/aircraft/PA28/avion.toml");
    const DA40: &str = include_str!("../../../assets/aircraft/DA40/avion.toml");

    #[test]
    fn fichiers_identiques_aux_avions_du_code() {
        // Les fichiers doivent redonner EXACTEMENT les avions d'avant la migration.
        for (text, code, preset) in [
            (C172, "C172", Aircraft::cessna_172()),
            (PA28, "PA28", Aircraft::piper_pa28()),
            (DA40, "DA40", Aircraft::diamond_da40()),
        ] {
            let def = Aircraft::from_toml(text).unwrap_or_else(|e| panic!("{code} : {e}"));
            assert_eq!(def.code, code);
            assert_eq!(def.aircraft, preset, "{code} : le fichier diffère des valeurs du code");
        }
    }

    #[test]
    fn tous_les_avions_du_dossier_sont_valides() {
        // Chaque assets/aircraft/<CODE>/avion.toml doit se lire, et son code
        // doit correspondre au nom du dossier.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/aircraft");
        let mut n = 0;
        for entry in std::fs::read_dir(&dir).expect("dossier assets/aircraft") {
            let path = entry.unwrap().path().join("avion.toml");
            if !path.is_file() {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let def = Aircraft::from_toml(&text).unwrap_or_else(|e| panic!("{} : {e}", path.display()));
            let folder = path.parent().unwrap().file_name().unwrap().to_string_lossy().to_string();
            assert_eq!(def.code, folder, "{} : code ≠ nom du dossier", path.display());
            n += 1;
        }
        assert!(n >= 4, "au moins C172, PA28, DA40, C421 ({n} trouvés)");
    }

    #[test]
    fn faute_de_frappe_refusee() {
        let bad = C172.replace("cd0 =", "cdO =");
        assert!(Aircraft::from_toml(&bad).is_err());
    }

    #[test]
    fn valeur_absurde_refusee() {
        let bad = C172.replace("masse_kg = 1013.0", "masse_kg = -5.0");
        let err = Aircraft::from_toml(&bad).unwrap_err();
        assert!(err.contains("masse_kg"), "{err}");
    }
}
