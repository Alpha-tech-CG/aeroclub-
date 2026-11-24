//! Vol de ville en ville (docs/monde-congo.md, étape M3).
//!
//! Le monde détaillé (relief fin, sol Sentinel, chunks OSM, aérodrome) est
//! celui de la région ACTIVE ; entre deux villes, le relief national prend le
//! relais (`relief_lointain.rs`). Quand l'avion est plus près de l'origine d'une
//! autre région que de la sienne et hors de la zone détaillée, on demande la
//! bascule : `monde::basculer` change l'origine du repère, recale l'avion et
//! reconstruit le décor régional À CHAUD, sans relancer le jeu.
//!
//! `ACADEMIE_SANS=transition` désactive la bascule (essais).

use bevy::prelude::*;

use crate::flight::Sim;
use crate::pages::AppState;

pub(crate) struct TransitionPlugin;

impl Plugin for TransitionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, surveiller.run_if(in_state(AppState::Flight)));
    }
}

/// Distance (km) entre deux points géographiques (approximation locale).
pub(crate) fn distance_km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let dn = (a.0 - b.0) * 110.574;
    let de = (a.1 - b.1) * 111.320 * ((a.0 + b.0) / 2.0).to_radians().cos();
    (dn * dn + de * de).sqrt()
}

/// Autre région dont on approche du point de bascule (à 60 km près).
pub(crate) fn region_proche(north: f32, east: f32) -> Option<String> {
    let ici = crate::region::local_to_geo(north, east);
    let active = crate::region::r();
    let d_active = distance_km(ici, (active.lat0, active.lon0));
    crate::region::entetes()
        .iter()
        .filter(|r| r.id != active.id)
        .map(|r| (distance_km(ici, (r.lat0, r.lon0)), r.id.clone()))
        .filter(|(d, _)| *d < d_active + 60.0)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

/// Région vers laquelle basculer depuis la position (nord, est) de la région
/// active, s'il y en a une plus proche et qu'on a quitté la zone détaillée.
pub(crate) fn region_suivante(north: f32, east: f32) -> Option<(String, String)> {
    if crate::region::dans_region(north, east) {
        return None;
    }
    let ici = crate::region::local_to_geo(north, east);
    let active = crate::region::r();
    let d_active = distance_km(ici, (active.lat0, active.lon0));
    crate::region::entetes()
        .iter()
        .filter(|r| r.id != active.id)
        .map(|r| (distance_km(ici, (r.lat0, r.lon0)), r.id.clone(), r.nom.clone()))
        .filter(|(d, _, _)| *d < d_active - 5.0)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id, nom)| (id, nom))
}

fn surveiller(
    time: Res<Time>,
    sim: Res<Sim>,
    mut annonce: ResMut<crate::carburant::Annonce>,
    mut bascule: ResMut<crate::monde::BasculeDemandee>,
    mut minuteur: Local<f32>,
    mut prechargees: Local<Vec<String>>,
    sols: Res<crate::sol_envoi::SolsGpu>,
    villes: Res<crate::villes::Villes>,
    mut attente: Local<u32>,
) {
    if bascule.0.is_some() || std::env::var("ACADEMIE_SANS").unwrap_or_default().split(',').any(|x| x == "transition") {
        return;
    }
    *minuteur += time.delta_secs();
    if *minuteur < 1.0 {
        return;
    }
    *minuteur = 0.0;
    let p = sim.0.state.position;
    // À l'approche (60 km avant la bascule), la région suivante est préparée en
    // arrière-plan : la bascule n'a plus qu'à construire le décor.
    if let Some(id) = region_proche(p.x, p.y) {
        if !prechargees.contains(&id) {
            prechargees.push(id.clone());
            crate::monde::precharger(id);
        }
    }
    let Some((id, nom)) = region_suivante(p.x, p.y) else { return };
    // On attend que le sol de la ville soit sur la carte graphique (8 s au plus).
    if !prechargees.contains(&id) {
        prechargees.push(id.clone());
        crate::monde::precharger(id.clone());
    }
    // …et que la ville préparée à l'avance soit finie (15 s au plus).
    if (!sols.pret(&id) || villes.en_preparation(&id)) && *attente < 15 {
        *attente += 1;
        return;
    }
    *attente = 0;
    prechargees.clear();
    info!("transition : {} → {id}", crate::region::r().id);
    annonce.dire(format!("Vous entrez dans la région de {nom}"));
    // Reconstruction à chaud au prochain passage de `monde::basculer`.
    bascule.0 = Some(id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brazzaville_pointe_noire_environ_390_km() {
        let d = distance_km((-4.25167, 15.25306), (-4.81333, 11.88583));
        assert!((370.0..400.0).contains(&d), "{d}");
    }

    #[test]
    fn bascule_a_mi_chemin_seulement() {
        // Région active des tests : Brazzaville. Près de Maya-Maya, rien.
        assert_eq!(region_suivante(0.0, 0.0), None);
        // À 300 km à l'ouest (près de Pointe-Noire) : Pointe-Noire.
        let (n, e) = crate::region::geo_to_local(-4.75, 12.2);
        assert_eq!(region_suivante(n, e).map(|x| x.0), Some("pointe-noire".to_string()));
        // Hors de la zone détaillée mais encore plus près de Maya-Maya que de toute
        // autre ville (les villes installées peuvent s'ajouter) : pas de bascule.
        let (n, e) = crate::region::geo_to_local(-4.25, 14.95);
        assert_eq!(region_suivante(n, e), None);
    }
}
