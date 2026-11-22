//! Situations de vol enregistrées : l'équivalent des vols sauvegardés `.FLT`
//! de FSX (voir `docs/etude-msfs2020.md` §10), pensé pour l'école.
//!
//! - **F10** : enregistre la situation du moment (position, vitesse, attitude,
//!   carburant, pannes, calage, météo, heure) dans
//!   `%APPDATA%/academie-pilotage/situations/situation-<n>.toml`.
//! - **F11** : reprend la dernière situation enregistrée (refaire une finale
//!   ratée, reprendre un vol interrompu).
//! - `ACADEMIE_SITUATION=chemin.toml` : démarre le vol dans cette situation.
//!
//! Le fichier est du texte lisible : l'instructeur peut l'ouvrir, lui donner
//! un `titre` et une `consigne` (« Panne moteur en vent arrière : choisis un
//! champ et pose-toi »), puis le donner à l'élève. La consigne est lue par
//! l'instructeur au chargement.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::carburant::Annonce;
use crate::flight::{FlightInput, Sim};
use crate::instructeur::Instructeur;
use crate::meteo::{Ciel, Meteo};
use crate::pages::AppState;
use crate::world::GameClock;

/// Une situation de vol (format du fichier).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Situation {
    /// Nom court affiché au chargement.
    #[serde(default)]
    pub(crate) titre: String,
    /// Consigne de l'instructeur, lue à voix haute au chargement.
    #[serde(default)]
    pub(crate) consigne: String,
    /// Heure du jeu (h décimales).
    pub(crate) heure: f32,
    /// Situation météo (« Beau temps », « Orageux »…).
    pub(crate) meteo: String,
    /// Position NED locale (m) : nord, est, bas.
    pub(crate) position: [f32; 3],
    /// Vitesse NED (m/s).
    pub(crate) vitesse: [f32; 3],
    /// Orientation (quaternion x, y, z, w).
    pub(crate) orientation: [f32; 4],
    /// Vitesses de rotation p, q, r (rad/s).
    pub(crate) rotation: [f32; 3],
    /// Réservoirs gauche, droit (L).
    pub(crate) carburant_l: [f32; 2],
    /// Régime disponible (0 = panne moteur, 1 = normal).
    pub(crate) moteur: f32,
    pub(crate) moteur_tourne: bool,
    /// Givre sur la cellule (0..1).
    pub(crate) givre: f32,
    pub(crate) qnh_reel: f32,
    pub(crate) qnh_affiche: f32,
    pub(crate) gaz: f32,
    pub(crate) volets: f32,
    pub(crate) frein_parking: bool,
    /// Région dont l'origine sert de repère à `position` (vide : Brazzaville,
    /// pour les fichiers enregistrés avant le monde « Congo continu »).
    #[serde(default)]
    pub(crate) region: String,
}

impl Situation {
    pub(crate) fn capturer(sim: &fdm::Simulation, input: &FlightInput, heure: f32, ciel: Ciel) -> Self {
        let st = &sim.state;
        Self {
            titre: String::new(),
            consigne: String::new(),
            heure,
            meteo: ciel.nom().to_string(),
            position: st.position.to_array(),
            vitesse: st.velocity.to_array(),
            orientation: st.orientation.to_array(),
            rotation: st.ang_vel.to_array(),
            carburant_l: sim.fuel_tanks,
            moteur: sim.engine_power(),
            moteur_tourne: sim.engine_running,
            givre: sim.ice,
            qnh_reel: sim.qnh_actual,
            qnh_affiche: sim.qnh_set,
            gaz: input.throttle,
            volets: input.flaps,
            frein_parking: input.parking,
            region: crate::region::r().id.clone(),
        }
    }

    /// Remet le simulateur dans cette situation.
    pub(crate) fn appliquer(&self, sim: &mut fdm::Simulation, input: &mut FlightInput) {
        let st = &mut sim.state;
        st.position = Vec3::from_array(self.position);
        // Position notée dans une autre région : on passe par la latitude et la
        // longitude pour la remettre dans le repère de la région active.
        let origine = if self.region.is_empty() { crate::region::REGION_DEFAUT } else { self.region.as_str() };
        if origine != crate::region::r().id {
            if let Some(o) = crate::region::region(origine) {
                let lat = o.lat0 + self.position[0] as f64 / 110_574.0;
                let lon = o.lon0 + self.position[1] as f64 / (111_320.0 * o.lat0.to_radians().cos());
                let (n, e) = crate::region::geo_to_local(lat, lon);
                st.position.x = n;
                st.position.y = e;
            }
        }
        st.velocity = Vec3::from_array(self.vitesse);
        st.orientation = Quat::from_array(self.orientation).normalize();
        st.ang_vel = Vec3::from_array(self.rotation);
        sim.set_tanks(self.carburant_l[0], self.carburant_l[1]);
        sim.engine_power = self.moteur.clamp(0.0, 1.0);
        sim.engine_running = self.moteur_tourne;
        if self.moteur_tourne {
            // Moteur en marche : circuit électrique et allumage aussi (sinon
            // l'avion vole « hors tension », jauges et radios éteintes).
            sim.magnetos = fdm::Magnetos::Both;
            sim.set_mixture(1.0);
            sim.master_on = true;
            sim.master_alt = true;
            sim.avionics_on = true;
        }
        sim.ice = self.givre.clamp(0.0, 1.0);
        // La batterie et l'avionique restent sous tension (même moteur arrêté :
        // une panne moteur ne coupe pas la radio).
        sim.master_on = true;
        sim.avionics_on = true;
        sim.qnh_actual = self.qnh_reel;
        sim.qnh_set = self.qnh_affiche;
        input.throttle = self.gaz.clamp(0.0, 1.0);
        input.flaps = self.volets.clamp(0.0, 1.0);
        input.parking = self.frein_parking;
    }

    pub(crate) fn ciel(&self) -> Ciel {
        Ciel::TOUS.into_iter().find(|c| c.nom() == self.meteo).unwrap_or_default()
    }

    pub(crate) fn lire(chemin: &Path) -> Result<Self, String> {
        let texte = std::fs::read_to_string(chemin).map_err(|e| format!("{}: {e}", chemin.display()))?;
        toml::from_str(&texte).map_err(|e| format!("{}: {e}", chemin.display()))
    }

    pub(crate) fn ecrire(&self, chemin: &Path) -> std::io::Result<()> {
        if let Some(d) = chemin.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(chemin, self.texte())
    }

    fn texte(&self) -> String {
        let corps = toml::to_string_pretty(self).unwrap_or_default();
        format!(
            "# Situation de vol — Académie de Pilotage Virtuelle.\n\
             # Remplissez `titre` et `consigne` pour en faire un exercice : la\n\
             # consigne est lue par l'instructeur quand l'élève charge la situation.\n\
             # Position en mètres (nord, est, bas), vitesses en m/s, carburant en litres.\n\n{corps}"
        )
    }
}

/// Dossier des situations enregistrées.
pub(crate) fn dossier() -> PathBuf {
    crate::career::data_dir().join("situations")
}

/// Situation la plus récente du dossier (par date de modification).
fn derniere(dossier: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dossier)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
}

pub(crate) struct SituationPlugin;

impl Plugin for SituationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Flight), au_demarrage)
            .add_systems(Update, touches.run_if(in_state(AppState::Flight)));
    }
}

#[allow(clippy::too_many_arguments)]
fn charger(
    s: &Situation,
    sim: &mut Sim,
    input: &mut FlightInput,
    clock: &mut GameClock,
    meteo: &mut Meteo,
    ins: &mut Instructeur,
    annonce: &mut Annonce,
    prevol: &mut crate::prevol::Prevol,
) {
    // Une situation est un vol déjà commencé : pas de visite prévol.
    prevol.actif = false;
    s.appliquer(&mut sim.0, input);
    clock.hours = s.heure.rem_euclid(24.0);
    meteo.ciel = s.ciel();
    let titre = if s.titre.is_empty() { format!("Situation reprise — {}", crate::region::r().nom) } else { s.titre.clone() };
    annonce.dire(titre);
    if !s.consigne.is_empty() {
        ins.consigne_exercice(&s.consigne);
    }
}

/// `ACADEMIE_SITUATION=chemin` : démarre dans la situation donnée.
fn au_demarrage(
    mut sim: ResMut<Sim>,
    mut input: ResMut<FlightInput>,
    mut clock: ResMut<GameClock>,
    mut meteo: ResMut<Meteo>,
    mut ins: ResMut<Instructeur>,
    mut annonce: ResMut<Annonce>,
    mut prevol: ResMut<crate::prevol::Prevol>,
    mut demandee: ResMut<crate::espace_instructeur::SituationDemandee>,
) {
    // Situation choisie dans l'espace instructeur, sinon `ACADEMIE_SITUATION`.
    let chemin = match demandee.0.take() {
        Some(c) => c,
        None => match std::env::var("ACADEMIE_SITUATION") {
            Ok(c) => PathBuf::from(c),
            Err(_) => return,
        },
    };
    match Situation::lire(&chemin) {
        Ok(s) => charger(&s, &mut sim, &mut input, &mut clock, &mut meteo, &mut ins, &mut annonce, &mut prevol),
        Err(e) => {
            warn!("situation illisible : {e}");
            annonce.dire("Situation illisible : voir le journal");
        }
    }
}

/// F10 : enregistrer ; F11 : reprendre la dernière.
#[allow(clippy::too_many_arguments)]
fn touches(
    keys: Res<ButtonInput<KeyCode>>,
    mut sim: ResMut<Sim>,
    mut input: ResMut<FlightInput>,
    mut clock: ResMut<GameClock>,
    mut meteo: ResMut<Meteo>,
    mut ins: ResMut<Instructeur>,
    mut annonce: ResMut<Annonce>,
    mut prevol: ResMut<crate::prevol::Prevol>,
) {
    if keys.just_pressed(KeyCode::F10) {
        let s = Situation::capturer(&sim.0, &input, clock.hours, meteo.ciel);
        let dir = dossier();
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let chemin = dir.join(format!("situation-{secs}.toml"));
        match s.ecrire(&chemin) {
            Ok(()) => annonce.dire("Situation enregistrée (F11 pour la reprendre)"),
            Err(e) => {
                warn!("enregistrement de la situation : {e}");
                annonce.dire("Impossible d'enregistrer la situation");
            }
        }
    }
    if keys.just_pressed(KeyCode::F11) {
        match derniere(&dossier()).map(|p| Situation::lire(&p)) {
            Some(Ok(s)) => charger(&s, &mut sim, &mut input, &mut clock, &mut meteo, &mut ins, &mut annonce, &mut prevol),
            Some(Err(e)) => {
                warn!("situation illisible : {e}");
                annonce.dire("Dernière situation illisible");
            }
            None => annonce.dire("Aucune situation enregistrée (F10 pour en créer une)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour_par_fichier() {
        let mut sim = fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::level_flight(600.0, 50.0));
        sim.state.orientation = Quat::from_rotation_z(0.8);
        sim.set_tanks(40.0, 55.0);
        sim.fail_engine();
        let input = FlightInput { throttle: 0.3, flaps: 0.33, parking: false, ..FlightInput::default() };
        let mut s = Situation::capturer(&sim, &input, 15.5, Ciel::Nuageux);
        s.titre = "Panne en vent arrière".into();
        s.consigne = "Choisis un champ et pose-toi.".into();
        let relu: Situation = toml::from_str(&s.texte()).unwrap();
        assert_eq!(relu, s);
        assert_eq!(relu.ciel(), Ciel::Nuageux);

        let mut autre = fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::on_ground());
        let mut i2 = FlightInput::default();
        relu.appliquer(&mut autre, &mut i2);
        assert!((autre.state.altitude() - 600.0).abs() < 1e-3);
        assert!((autre.fuel_l - 95.0).abs() < 1e-3 && autre.engine_power() == 0.0);
        assert!((i2.flaps - 0.33).abs() < 1e-6 && !i2.parking);
    }

    #[test]
    fn exemple_d_exercice_lisible() {
        let s: Situation = toml::from_str(include_str!("../../../assets/situations/panne_vent_arriere.toml")).unwrap();
        assert!(!s.consigne.is_empty() && s.moteur == 0.0 && s.ciel() == Ciel::Beau);
    }

    #[test]
    fn consigne_facultative_et_fautes_refusees() {
        let s = Situation::capturer(&fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::on_ground()), &FlightInput::default(), 9.0, Ciel::Beau);
        let mut t = toml::to_string(&s).unwrap();
        t = t.replace("titre = \"\"\n", "").replace("consigne = \"\"\n", "");
        assert!(toml::from_str::<Situation>(&t).is_ok());
        assert!(toml::from_str::<Situation>(&format!("{t}\nvittesse_max = 3\n")).is_err());
    }
}
