//! Plan de vol (cahier des charges §5.5) : itinéraire, altitude, carburant,
//! passagers, heure — puis vérifications avant de pouvoir planifier le vol :
//! carburant suffisant (réserve réglementaire de 30 min), autonomie, masse au
//! décollage, altitude hors de la couche givrante, retour avant la nuit.
//!
//! Le carburant et la masse choisis sont appliqués à l'avion au lancement du
//! vol (`appliquer`).

use serde::{Deserialize, Serialize};

/// Itinéraire au départ et à l'arrivée de Brazzaville Maya-Maya (FCBB) :
/// nom et distance totale (NM).
pub(crate) const ITINERAIRES: [(&str, f32); 4] = [
    ("Tour de piste à Maya-Maya", 5.0),
    ("Local : fleuve Congo et rapides du Djoué", 20.0),
    ("Navigation : Kintélé – Ignié, retour", 50.0),
    ("Navigation longue : Ignié – plateaux Batéké, retour", 110.0),
];

/// Vitesse de croisière retenue pour le calcul (kt, ~75 % au C172).
pub(crate) const CROISIERE_KT: f32 = 110.0;
/// Temps forfaitaire départ + arrivée (roulage, montée, intégration, poser), h.
const TEMPS_TERRAIN_H: f32 = 0.2;
/// Consommation de croisière (fraction de la conso plein gaz de l'avion).
const FRACTION_CROISIERE: f32 = 0.85;
/// Roulage et point fixe (L).
const ROULAGE_L: f32 = 5.0;
/// Réserve finale VFR de jour (h).
const RESERVE_H: f32 = 0.5;
/// Masses forfaitaires (kg) : pilote, chaque passager / instructeur, bagages.
const MASSE_PERSONNE: f32 = 80.0;
const MASSE_BAGAGES: f32 = 10.0;
/// Le modèle de vol compte une provision équipage dans `Aircraft::mass` : la
/// masse à vide est `mass − PROVISION_EQUIPAGE` (767 kg pour le C172S).
const PROVISION_EQUIPAGE: f32 = 246.0;
/// Coucher du soleil à Brazzaville (heure locale, à peu près constant toute l'année).
pub(crate) const COUCHER_H: f32 = 18.0;
/// Base de la couche givrante de la météo par défaut (ft au-dessus du terrain
/// ≈ 1 500 m) ; l'altitude de croisière doit rester en dessous.
const BASE_GIVRAGE_FT: f32 = 1500.0 * 3.280_84 + 1047.0;

/// Choix du pilote, enregistré avec le vol planifié.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PlanVol {
    pub(crate) itineraire: usize,
    /// Altitude de croisière (ft).
    pub(crate) altitude_ft: f32,
    /// Carburant embarqué (L).
    pub(crate) carburant_l: f32,
    pub(crate) passagers: u32,
}

impl Default for PlanVol {
    fn default() -> Self {
        Self { itineraire: 0, altitude_ft: 2500.0, carburant_l: 120.0, passagers: 0 }
    }
}

/// Ce que le jeu sait de l'avion pour le calcul.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AvionPlan {
    pub(crate) capacite_l: f32,
    pub(crate) conso_plein_gaz_lph: f32,
    pub(crate) masse_modele: f32,
    pub(crate) places: u32,
}

impl AvionPlan {
    pub(crate) fn depuis(a: &fdm::Aircraft) -> Self {
        Self { capacite_l: a.fuel_capacity_l, conso_plein_gaz_lph: a.fuel_burn_lph, masse_modele: a.mass, places: 4 }
    }
    fn masse_vide(&self) -> f32 {
        self.masse_modele - PROVISION_EQUIPAGE
    }
    /// Masse maximale au décollage = masse du modèle + plein complet (C172S : 1 158 kg).
    pub(crate) fn mtow(&self) -> f32 {
        self.masse_modele + self.capacite_l * fdm::FUEL_DENSITY_KG_PER_L
    }
    fn conso_croisiere(&self) -> f32 {
        self.conso_plein_gaz_lph * FRACTION_CROISIERE
    }
}

/// Résultat d'une vérification : `Bloquant` interdit de planifier le vol.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Niveau {
    Ok,
    Attention,
    Bloquant,
}

#[derive(Clone, Debug)]
pub(crate) struct Verification {
    pub(crate) niveau: Niveau,
    pub(crate) texte: String,
}

/// Chiffres du plan (affichés et vérifiés).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Calcul {
    pub(crate) distance_nm: f32,
    pub(crate) duree_h: f32,
    pub(crate) carburant_necessaire_l: f32,
    pub(crate) autonomie_h: f32,
    pub(crate) masse_kg: f32,
    pub(crate) mtow_kg: f32,
    pub(crate) arrivee_h: f32,
}

/// Occupants : pilote + passagers (+ instructeur en vol encadré).
fn occupants(p: &PlanVol, instructeur: bool) -> u32 {
    1 + p.passagers + instructeur as u32
}

pub(crate) fn calculer(p: &PlanVol, a: &AvionPlan, heure: u32, instructeur: bool) -> Calcul {
    let distance_nm = ITINERAIRES.get(p.itineraire).map(|x| x.1).unwrap_or(5.0);
    let duree_h = distance_nm / CROISIERE_KT + TEMPS_TERRAIN_H;
    let conso = a.conso_croisiere();
    let carburant_necessaire_l = ROULAGE_L + conso * (duree_h + RESERVE_H);
    let autonomie_h = ((p.carburant_l - ROULAGE_L) / conso).max(0.0);
    let masse_kg = masse_sans_carburant(p, a, instructeur) + p.carburant_l * fdm::FUEL_DENSITY_KG_PER_L;
    Calcul {
        distance_nm,
        duree_h,
        carburant_necessaire_l,
        autonomie_h,
        masse_kg,
        mtow_kg: a.mtow(),
        arrivee_h: heure as f32 + duree_h,
    }
}

/// Masse de l'avion sans carburant : à vide + occupants + bagages.
pub(crate) fn masse_sans_carburant(p: &PlanVol, a: &AvionPlan, instructeur: bool) -> f32 {
    a.masse_vide() + occupants(p, instructeur) as f32 * MASSE_PERSONNE + MASSE_BAGAGES
}

fn hhmm(h: f32) -> String {
    let m = (h * 60.0).round() as i32;
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Vérifications du §5.5 : carburant, autonomie, masse, places, météo, nuit.
pub(crate) fn verifier(p: &PlanVol, a: &AvionPlan, heure: u32, instructeur: bool) -> Vec<Verification> {
    let c = calculer(p, a, heure, instructeur);
    let mut v = Vec::new();
    let mut ajouter = |niveau: Niveau, texte: String| v.push(Verification { niveau, texte });

    // Carburant : vol + 30 min de réserve + roulage.
    if p.carburant_l > a.capacite_l + 0.1 {
        ajouter(Niveau::Bloquant, format!("Carburant : {:.0} L dépasse la capacité ({:.0} L)", p.carburant_l, a.capacite_l));
    } else if p.carburant_l + 0.1 < c.carburant_necessaire_l {
        ajouter(
            Niveau::Bloquant,
            format!("Carburant insuffisant : {:.0} L à bord, {:.0} L nécessaires (vol + 30 min de réserve)", p.carburant_l, c.carburant_necessaire_l),
        );
    } else if p.carburant_l < c.carburant_necessaire_l * 1.15 {
        ajouter(Niveau::Attention, format!("Carburant juste : {:.0} L pour {:.0} L nécessaires", p.carburant_l, c.carburant_necessaire_l));
    } else {
        ajouter(Niveau::Ok, format!("Carburant : {:.0} L pour {:.0} L nécessaires", p.carburant_l, c.carburant_necessaire_l));
    }
    ajouter(
        if c.autonomie_h >= c.duree_h + RESERVE_H { Niveau::Ok } else { Niveau::Bloquant },
        format!("Autonomie {} pour un vol de {} ({:.0} NM)", hhmm(c.autonomie_h), hhmm(c.duree_h), c.distance_nm),
    );

    // Masse et places.
    let n = occupants(p, instructeur);
    if n > a.places {
        ajouter(Niveau::Bloquant, format!("{n} personnes à bord pour {} places", a.places));
    }
    if c.masse_kg > c.mtow_kg + 0.5 {
        ajouter(
            Niveau::Bloquant,
            format!("Masse {:.0} kg : dépasse la masse maximale ({:.0} kg) — moins de carburant ou de passagers", c.masse_kg, c.mtow_kg),
        );
    } else {
        ajouter(Niveau::Ok, format!("Masse au décollage {:.0} kg (maximum {:.0} kg)", c.masse_kg, c.mtow_kg));
    }

    // Météo : rester sous la couche givrante, au-dessus du relief local.
    if p.altitude_ft >= BASE_GIVRAGE_FT {
        ajouter(Niveau::Bloquant, format!("Altitude {:.0} ft : dans la couche givrante (base ≈ {:.0} ft)", p.altitude_ft, BASE_GIVRAGE_FT));
    } else if p.altitude_ft < 2000.0 {
        ajouter(Niveau::Attention, format!("Altitude {:.0} ft : à moins de 1 000 ft du sol au-dessus de la ville", p.altitude_ft));
    } else {
        ajouter(Niveau::Ok, format!("Météo : vent du 230° faible, croisière {:.0} ft sous la couche givrante", p.altitude_ft));
    }

    // Vol de jour : retour avant le coucher du soleil.
    if c.arrivee_h > COUCHER_H {
        ajouter(Niveau::Bloquant, format!("Arrivée vers {} : après le coucher du soleil ({}), vol de nuit interdit", hhmm(c.arrivee_h), hhmm(COUCHER_H)));
    } else {
        ajouter(Niveau::Ok, format!("Arrivée prévue vers {}, de jour", hhmm(c.arrivee_h)));
    }
    v
}

/// Le plan peut être déposé (aucune vérification bloquante).
pub(crate) fn valide(v: &[Verification]) -> bool {
    v.iter().all(|x| x.niveau != Niveau::Bloquant)
}

/// Applique le plan à l'avion au lancement : carburant embarqué et masse.
pub(crate) fn appliquer(p: &PlanVol, sim: &mut fdm::Simulation, instructeur: bool) {
    let a = AvionPlan::depuis(&sim.aircraft);
    sim.aircraft.mass = masse_sans_carburant(p, &a, instructeur);
    sim.set_fuel(p.carburant_l.min(a.capacite_l));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c172() -> AvionPlan {
        AvionPlan::depuis(&fdm::Aircraft::cessna_172())
    }

    #[test]
    fn plan_par_defaut_valide() {
        let v = verifier(&PlanVol::default(), &c172(), 9, false);
        assert!(valide(&v), "{v:?}");
    }

    #[test]
    fn carburant_insuffisant_pour_la_navigation_longue() {
        let p = PlanVol { itineraire: 3, carburant_l: 40.0, ..Default::default() };
        let v = verifier(&p, &c172(), 9, false);
        assert!(!valide(&v));
        assert!(v.iter().any(|x| x.niveau == Niveau::Bloquant && x.texte.contains("insuffisant")));
        // Avec le plein, ça passe.
        let p = PlanVol { carburant_l: 201.0, ..p };
        assert!(valide(&verifier(&p, &c172(), 9, false)));
    }

    #[test]
    fn plein_complet_et_trois_passagers_trop_lourd() {
        // Comme au vrai C172 : pleins + 4 adultes dépasse la masse maximale.
        let p = PlanVol { carburant_l: 201.0, passagers: 3, ..Default::default() };
        let v = verifier(&p, &c172(), 9, false);
        assert!(v.iter().any(|x| x.niveau == Niveau::Bloquant && x.texte.contains("Masse")));
        // Moins de carburant : on repasse sous la masse maximale.
        let p = PlanVol { carburant_l: 80.0, ..p };
        assert!(valide(&verifier(&p, &c172(), 9, false)));
    }

    #[test]
    fn places_givrage_et_nuit() {
        // Instructeur + pilote + 3 passagers : 5 personnes pour 4 places.
        let p = PlanVol { passagers: 3, carburant_l: 60.0, ..Default::default() };
        assert!(!valide(&verifier(&p, &c172(), 9, true)));
        let p = PlanVol { altitude_ft: 7000.0, ..Default::default() };
        assert!(!valide(&verifier(&p, &c172(), 9, false)));
        // Navigation longue lancée à 17 h : retour de nuit.
        let p = PlanVol { itineraire: 3, carburant_l: 201.0, ..Default::default() };
        assert!(!valide(&verifier(&p, &c172(), 17, false)));
    }

    #[test]
    fn appliquer_regle_carburant_et_masse() {
        let mut sim = fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::on_ground());
        appliquer(&PlanVol { carburant_l: 80.0, passagers: 1, ..Default::default() }, &mut sim, false);
        assert!((sim.fuel_l() - 80.0).abs() < 1e-3);
        // 767 kg à vide + 2 × 80 kg + 10 kg de bagages.
        assert!((sim.aircraft.mass - 937.0).abs() < 1e-3, "{}", sim.aircraft.mass);
    }
}
