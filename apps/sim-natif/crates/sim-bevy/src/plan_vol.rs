//! Plan de vol (cahier des charges §5.5) préparé comme en aéronautique : une
//! route tracée sur la carte de navigation (points de report VFR), un journal
//! de navigation (route vraie, dérive due au vent, cap, vitesse sol, temps et
//! carburant par branche), puis les vérifications avant de déposer le plan :
//! carburant (réserve de 30 min), autonomie, masse, places, couche givrante,
//! zone interdite de Kinshasa, retour avant la nuit.
//!
//! Repère : (nord, est) en mètres depuis FCBB, comme le reste du jeu.

use serde::{Deserialize, Serialize};

/// Points de report VFR de la CTR de Brazzaville (code, repère, latitude,
/// longitude), d'après la VAC de Maya-Maya (AIP ASECNA, 2018) : positions
/// relevées sur la carte, à ±1 km près.
pub(crate) const POINTS: [(&str, &str, f64, f64); 11] = [
    ("NE", "P. K. Rouge (Km 45)", -4.0000, 15.3583),
    ("N1", "Ngidi", -4.0655, 15.1038),
    ("N2", "Nord Loumou", -4.1883, 15.2163),
    ("NW", "Kibossi", -4.1893, 15.0450),
    ("E2", "Kingoma", -4.1728, 15.2633),
    ("E1", "Cimetière", -4.2167, 15.2833),
    ("V", "Verticale terrain", -4.2333, 15.2467),
    ("C", "Ngoma Tsé-Tsé", -4.2517, 15.2017),
    ("W2", "Djoué (fleuve)", -4.3033, 15.2367),
    ("W1", "Nganga-Lingolo", -4.3317, 15.1650),
    ("B", "Fleuve (est)", -4.3050, 15.3917),
];

/// Zones réglementées autour de Brazzaville (d'après la VAC) : nom, centre
/// (latitude, longitude), rayon (m), interdite (P) ou dangereuse (D).
pub(crate) const ZONES: [(&str, f64, f64, f32, bool); 8] = [
    ("FCP 1", -4.2400, 15.2550, 900.0, true),
    ("FCP 3", -4.2583, 15.2950, 700.0, true),
    ("FCD 7", -4.1200, 15.3133, 4600.0, false),
    ("FCD 8", -4.1917, 15.1467, 4700.0, false),
    ("FZP 2", -4.3233, 15.2500, 1100.0, true),
    ("FZP 4", -4.3067, 15.3050, 3300.0, true),
    ("FZP 5", -4.3633, 15.2617, 1100.0, true),
    ("FZR 2", -4.3467, 15.3083, 2600.0, true),
];

/// Itinéraires préparés : nom et points de report (au départ et à l'arrivée
/// de Maya-Maya). Le dernier est la route tracée par le pilote sur la carte.
pub(crate) const ITINERAIRES: [(&str, &[&str]); 5] = [
    ("Tour de piste à Maya-Maya", &[]),
    ("Local ouest : W2 – W1 – C", &["W2", "W1", "C"]),
    ("Navigation nord-ouest : N2 – N1 – NW – C", &["N2", "N1", "NW", "C"]),
    ("Navigation nord-est : N2 – NE (Km 45) – E1", &["N2", "NE", "E1"]),
    ("Route tracée sur la carte", &[]),
];
/// Index de l'itinéraire « route tracée sur la carte ».
pub(crate) const ROUTE_LIBRE: usize = 4;

/// Distance d'un tour de piste (NM).
const TOUR_DE_PISTE_NM: f32 = 5.0;
/// Vitesse propre de croisière retenue pour le calcul (kt, ~75 % au C172).
pub(crate) const CROISIERE_KT: f32 = 110.0;
/// Vent de la météo par défaut (direction d'où il vient, force en kt).
pub(crate) const VENT: (f32, f32) = (230.0, 8.0);
/// Déclinaison magnétique à Brazzaville : 2° Ouest (VAC, 2015). Négative à l'ouest.
pub(crate) const DECLINAISON_DEG: f32 = -2.0;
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
/// Base de la couche givrante de la météo par défaut (ft) : 1 500 m au-dessus du terrain.
pub(crate) const BASE_GIVRAGE_FT: f32 = 1500.0 * 3.280_84 + 1047.0;
/// CTR de Brazzaville (classe D) : rayon autour du VOR (m), plafond 900 m sol.
pub(crate) const CTR_RAYON_M: f32 = 25_000.0;

/// (nord, est) → (latitude, longitude).
pub(crate) fn vers_geo(p: [f32; 2]) -> (f64, f64) {
    let lat = crate::region::r().lat0 + p[0] as f64 / 110_574.0;
    let lon = crate::region::r().lon0 + p[1] as f64 / (111_320.0 * crate::region::r().lat0.to_radians().cos());
    (lat, lon)
}

const M_PAR_NM: f32 = 1852.0;

/// Position (nord, est) d'un point de report.
pub(crate) fn point(code: &str) -> Option<[f32; 2]> {
    POINTS.iter().find(|p| p.0 == code).map(|p| {
        let (n, e) = crate::region::geo_to_local(p.2, p.3);
        [n, e]
    })
}

/// Nom affiché d'un point de la route : point de report proche, sinon coordonnées.
pub(crate) fn nom_point(p: [f32; 2]) -> String {
    for (code, nom, _, _) in POINTS {
        if let Some(q) = point(code) {
            if dist(p, q) < 600.0 {
                return format!("{code} {nom}");
            }
        }
    }
    format!("Point {:.1} NM au {:03.0}°", dist([0.0, 0.0], p) / M_PAR_NM, route_vraie([0.0, 0.0], p))
}

/// Accroche un clic sur la carte au point de report le plus proche (< 1,2 km).
pub(crate) fn accrocher(p: [f32; 2]) -> [f32; 2] {
    POINTS
        .iter()
        .filter_map(|x| point(x.0))
        .filter(|q| dist(p, *q) < 1200.0)
        .min_by(|a, b| dist(p, *a).total_cmp(&dist(p, *b)))
        .unwrap_or(p)
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Route vraie (°) de a vers b.
pub(crate) fn route_vraie(a: [f32; 2], b: [f32; 2]) -> f32 {
    (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees().rem_euclid(360.0)
}

/// Choix du pilote, enregistré avec le vol planifié.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PlanVol {
    pub(crate) itineraire: usize,
    /// Altitude de croisière (ft).
    pub(crate) altitude_ft: f32,
    /// Carburant embarqué (L).
    pub(crate) carburant_l: f32,
    pub(crate) passagers: u32,
    /// Points tournants (nord, est) entre le départ et le retour à Maya-Maya.
    #[serde(default)]
    pub(crate) route: Vec<[f32; 2]>,
}

impl Default for PlanVol {
    fn default() -> Self {
        Self { itineraire: 0, altitude_ft: 2500.0, carburant_l: 120.0, passagers: 0, route: Vec::new() }
    }
}

impl PlanVol {
    /// Choisit un itinéraire préparé (la route est remplie avec ses points).
    pub(crate) fn choisir_itineraire(&mut self, i: usize) {
        self.itineraire = i.min(ITINERAIRES.len() - 1);
        if self.itineraire != ROUTE_LIBRE {
            self.route = ITINERAIRES[self.itineraire].1.iter().filter_map(|c| point(c)).collect();
        }
    }

    /// Ajoute un point tracé sur la carte (la route devient « tracée »).
    pub(crate) fn ajouter_point(&mut self, p: [f32; 2]) {
        self.itineraire = ROUTE_LIBRE;
        self.route.push(accrocher(p));
    }

    pub(crate) fn retirer_point(&mut self) {
        self.itineraire = ROUTE_LIBRE;
        self.route.pop();
    }

    /// Points de la route complète : Maya-Maya, points tournants, Maya-Maya.
    pub(crate) fn trace(&self) -> Vec<[f32; 2]> {
        let mut v = vec![[0.0, 0.0]];
        v.extend(self.route.iter().copied());
        v.push([0.0, 0.0]);
        v
    }
}

/// Une branche du journal de navigation.
#[derive(Clone, Debug)]
pub(crate) struct Branche {
    pub(crate) de: String,
    pub(crate) vers: String,
    /// Route vraie, dérive (+ = vent de la droite), cap magnétique (°).
    pub(crate) rv: f32,
    pub(crate) derive: f32,
    pub(crate) cm: f32,
    /// Vitesse sol (kt), distance (NM), temps (min), carburant (L).
    pub(crate) vs: f32,
    pub(crate) dist_nm: f32,
    pub(crate) temps_min: f32,
    pub(crate) carburant_l: f32,
}

/// Triangle des vitesses : (dérive en °, vitesse sol en kt) pour une route
/// vraie, une vitesse propre et un vent (direction d'où il vient, force).
pub(crate) fn triangle_des_vitesses(rv: f32, vp: f32, vent: (f32, f32)) -> (f32, f32) {
    let theta = (vent.0 - rv).to_radians();
    // Vent de la droite (theta > 0) : on corrige vers la droite (dérive > 0).
    let x = (vent.1 * theta.sin() / vp).clamp(-1.0, 1.0).asin();
    let vs = vp * x.cos() - vent.1 * theta.cos();
    (x.to_degrees(), vs.max(1.0))
}

/// Journal de navigation de la route (vide pour un tour de piste).
pub(crate) fn journal(p: &PlanVol, a: &AvionPlan) -> Vec<Branche> {
    let t = p.trace();
    if t.len() <= 2 {
        return Vec::new();
    }
    let nom = |i: usize, q: [f32; 2]| if i == 0 || i == t.len() - 1 { "FCBB Maya-Maya".to_string() } else { nom_point(q) };
    t.windows(2)
        .enumerate()
        .map(|(i, w)| {
            let rv = route_vraie(w[0], w[1]);
            let (derive, vs) = triangle_des_vitesses(rv, CROISIERE_KT, VENT);
            let dist_nm = dist(w[0], w[1]) / M_PAR_NM;
            let temps_min = dist_nm / vs * 60.0;
            Branche {
                de: nom(i, w[0]),
                vers: nom(i + 1, w[1]),
                rv,
                derive,
                cm: (rv + derive - DECLINAISON_DEG).rem_euclid(360.0),
                vs,
                dist_nm,
                temps_min,
                carburant_l: a.conso_croisiere() * temps_min / 60.0,
            }
        })
        .collect()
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
    pub(crate) fn conso_croisiere(&self) -> f32 {
        self.conso_plein_gaz_lph * FRACTION_CROISIERE
    }
}

/// Résultat d'une vérification : `Bloquant` interdit de déposer le plan.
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
    let j = journal(p, a);
    let (distance_nm, vol_h) = if j.is_empty() {
        (TOUR_DE_PISTE_NM, TOUR_DE_PISTE_NM / CROISIERE_KT)
    } else {
        (j.iter().map(|b| b.dist_nm).sum(), j.iter().map(|b| b.temps_min).sum::<f32>() / 60.0)
    };
    let duree_h = vol_h + TEMPS_TERRAIN_H;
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

pub(crate) fn hhmm(h: f32) -> String {
    let m = (h * 60.0).round() as i32;
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Vérifications du §5.5 : carburant, autonomie, masse, places, espace aérien, météo, nuit.
pub(crate) fn verifier(p: &PlanVol, a: &AvionPlan, heure: u32, instructeur: bool) -> Vec<Verification> {
    let c = calculer(p, a, heure, instructeur);
    let mut v = Vec::new();
    let mut ajouter = |niveau: Niveau, texte: String| v.push(Verification { niveau, texte });

    // Route : sur la carte, hors de la zone interdite de Kinshasa.
    if p.itineraire == ROUTE_LIBRE && p.route.is_empty() {
        ajouter(Niveau::Bloquant, "Route vide : clique sur la carte pour placer tes points tournants".into());
    }
    let t = p.trace();
    // Échantillons tous les 300 m le long de la route.
    let mut echantillons = Vec::new();
    for w in t.windows(2) {
        let n = (dist(w[0], w[1]) / 300.0).ceil().max(1.0) as usize;
        for k in 0..=n {
            let u = k as f32 / n as f32;
            echantillons.push([w[0][0] + (w[1][0] - w[0][0]) * u, w[0][1] + (w[1][1] - w[0][1]) * u]);
        }
    }
    if echantillons.iter().any(|q| {
        let (lat, lon) = vers_geo(*q);
        crate::atlas::pays_de(lat, lon) == Some("CD")
    }) {
        ajouter(Niveau::Bloquant, "Route en territoire de la R. D. Congo (au-delà du fleuve) : vol international non autorisé".into());
    }
    for (nom, lat, lon, r, interdite) in ZONES {
        let (zn, ze) = crate::region::geo_to_local(lat, lon);
        // Le départ et l'arrivée (moins de 3 km de Maya-Maya) suivent les cheminements de la TWR.
        let touche = echantillons.iter().any(|q| dist(*q, [0.0, 0.0]) > 3000.0 && dist(*q, [zn, ze]) < r);
        if touche && interdite {
            ajouter(Niveau::Bloquant, format!("Route dans la zone interdite {nom}"));
        } else if touche {
            ajouter(Niveau::Attention, format!("Route dans la zone dangereuse {nom} : activité annoncée par la TWR"));
        }
    }
    let nav = crate::carte_nav::NAV;
    if p.route.iter().any(|q| q[0] < nav.n0 || q[0] > nav.n1 || q[1] < nav.e0 || q[1] > nav.e1) {
        ajouter(Niveau::Bloquant, "Point hors de la carte de navigation".into());
    }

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
        ajouter(Niveau::Ok, format!("Météo : vent {:03.0}° / {:.0} kt, croisière {:.0} ft sous la couche givrante", VENT.0, VENT.1, p.altitude_ft));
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

/// Route du plan de vol suivie en vol : points (nom, nord/est) et prochain point.
#[derive(bevy::prelude::Resource, Default, Clone, Debug)]
pub(crate) struct RouteActive {
    pub(crate) points: Vec<(String, [f32; 2])>,
    pub(crate) prochain: usize,
}

/// Rayon (m) dans lequel un point tournant est considéré comme passé.
const POINT_PASSE_M: f32 = 750.0;

impl RouteActive {
    /// Route d'un plan de vol : ses points tournants puis le retour à Maya-Maya
    /// (vide pour un tour de piste).
    pub(crate) fn depuis(p: &PlanVol) -> Self {
        if p.route.is_empty() {
            return Self::default();
        }
        let mut points: Vec<_> = p.route.iter().map(|q| (nom_point(*q), *q)).collect();
        points.push(("FCBB Maya-Maya".into(), [0.0, 0.0]));
        Self { points, prochain: 0 }
    }

    /// Outil de dev : `ACADEMIE_ROUTE=MF,DR,KN` charge une route au démarrage.
    pub(crate) fn depuis_env() -> Self {
        let Ok(v) = std::env::var("ACADEMIE_ROUTE") else { return Self::default() };
        let route = v.split(',').filter_map(|c| point(c.trim())).collect();
        Self::depuis(&PlanVol { route, ..PlanVol::default() })
    }

    /// Passe au point suivant une fois le point courant atteint.
    pub(crate) fn avancer(&mut self, pos: [f32; 2]) {
        while let Some((_, q)) = self.points.get(self.prochain) {
            if self.prochain + 1 < self.points.len() && dist(pos, *q) < POINT_PASSE_M {
                self.prochain += 1;
            } else {
                break;
            }
        }
    }

    /// Prochain point : (nom, route vraie à suivre en °, distance en NM).
    pub(crate) fn guidage(&self, pos: [f32; 2]) -> Option<(&str, f32, f32)> {
        let (nom, q) = self.points.get(self.prochain)?;
        Some((nom, route_vraie(pos, *q), dist(pos, *q) / M_PAR_NM))
    }
}

/// Suit la route en vol (prochain point tournant).
pub(crate) fn suivre_route(sim: bevy::prelude::Res<crate::flight::Sim>, mut r: bevy::prelude::ResMut<RouteActive>) {
    let p = sim.0.state.position;
    r.avancer([p.x, p.y]);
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

    fn plan(i: usize) -> PlanVol {
        let mut p = PlanVol::default();
        p.choisir_itineraire(i);
        p
    }

    #[test]
    fn plan_par_defaut_valide() {
        let v = verifier(&PlanVol::default(), &c172(), 9, false);
        assert!(valide(&v), "{v:?}");
    }

    #[test]
    fn triangle_des_vitesses_classique() {
        // Vent de face : pas de dérive, vitesse sol réduite d'autant.
        let (x, vs) = triangle_des_vitesses(230.0, 110.0, (230.0, 10.0));
        assert!(x.abs() < 1e-3 && (vs - 100.0).abs() < 1e-3);
        // Vent de travers venant de la droite : on corrige vers la droite.
        let (x, vs) = triangle_des_vitesses(140.0, 110.0, (230.0, 20.0));
        assert!((x - (20.0_f32 / 110.0).asin().to_degrees()).abs() < 1e-3 && vs < 110.0);
        // Vent arrière : vitesse sol augmentée.
        assert!(triangle_des_vitesses(50.0, 110.0, (230.0, 10.0)).1 > 119.0);
    }

    #[test]
    fn journal_de_la_navigation_nord() {
        let p = plan(2);
        let j = journal(&p, &c172());
        assert_eq!(j.len(), 5);
        assert!(j[0].de.starts_with("FCBB") && j[0].vers.starts_with("N2") && j[4].vers.starts_with("FCBB"));
        // N2 est au nord-ouest de Maya-Maya ; déclinaison 2° W : Cm = Rv + X + 2.
        assert!(j[0].rv > 270.0 && j[0].rv < 360.0, "{}", j[0].rv);
        assert!(((j[0].cm - j[0].rv - j[0].derive).rem_euclid(360.0) - 2.0).abs() < 1e-3);
        let total: f32 = j.iter().map(|b| b.dist_nm).sum();
        assert!(total > 20.0 && total < 45.0, "{total}");
        assert!(valide(&verifier(&p, &c172(), 9, false)));
    }

    #[test]
    fn route_tracee_accrochee_aux_points_et_zone_interdite() {
        let mut p = PlanVol::default();
        let n2 = point("N2").unwrap();
        p.ajouter_point([n2[0] + 400.0, n2[1] - 300.0]);
        assert_eq!(p.itineraire, ROUTE_LIBRE);
        assert_eq!(p.route[0], n2, "accroché au point de report");
        assert!(nom_point(p.route[0]).starts_with("N2"));
        // Un point à Kinshasa, au-delà du fleuve : route refusée.
        let (n, e) = crate::region::geo_to_local(-4.33, 15.31);
        p.ajouter_point([n, e]);
        let v = verifier(&p, &c172(), 9, false);
        assert!(v.iter().any(|x| x.niveau == Niveau::Bloquant && x.texte.contains("R. D. Congo")), "{v:?}");
        p.retirer_point();
        assert!(valide(&verifier(&p, &c172(), 9, false)));
        // Route tracée vide : rien à déposer.
        p.retirer_point();
        assert!(!valide(&verifier(&p, &c172(), 9, false)));
    }

    #[test]
    fn carburant_insuffisant_pour_la_navigation_longue() {
        let p = PlanVol { carburant_l: 30.0, ..plan(3) };
        let v = verifier(&p, &c172(), 9, false);
        assert!(v.iter().any(|x| x.niveau == Niveau::Bloquant && x.texte.contains("insuffisant")));
        let p = PlanVol { carburant_l: 201.0, ..p };
        assert!(valide(&verifier(&p, &c172(), 9, false)));
    }

    #[test]
    fn plein_complet_et_trois_passagers_trop_lourd() {
        let p = PlanVol { carburant_l: 201.0, passagers: 3, ..Default::default() };
        let v = verifier(&p, &c172(), 9, false);
        assert!(v.iter().any(|x| x.niveau == Niveau::Bloquant && x.texte.contains("Masse")));
        let p = PlanVol { carburant_l: 80.0, ..p };
        assert!(valide(&verifier(&p, &c172(), 9, false)));
    }

    #[test]
    fn places_givrage_et_nuit() {
        let p = PlanVol { passagers: 3, carburant_l: 60.0, ..Default::default() };
        assert!(!valide(&verifier(&p, &c172(), 9, true)));
        let p = PlanVol { altitude_ft: 7000.0, ..Default::default() };
        assert!(!valide(&verifier(&p, &c172(), 9, false)));
        let p = PlanVol { carburant_l: 201.0, ..plan(3) };
        // Départ à 18 h : retour après le coucher du soleil.
        assert!(!valide(&verifier(&p, &c172(), 18, false)));
    }

    #[test]
    fn route_suivie_en_vol() {
        let p = plan(2);
        let mut r = RouteActive::depuis(&p);
        assert_eq!(r.points.len(), 5);
        assert!(r.points[0].0.starts_with("N2") && r.points[4].0.starts_with("FCBB"));
        let (_, rv, d) = r.guidage([0.0, 0.0]).unwrap();
        assert!(rv > 270.0 && d > 2.0);
        // Passage à la verticale de N2 : on vise N1.
        r.avancer(r.points[0].1);
        assert!(r.guidage([0.0, 0.0]).unwrap().0.starts_with("N1"));
        // Le dernier point (Maya-Maya) reste affiché jusqu'au bout.
        r.prochain = 4;
        r.avancer([0.0, 0.0]);
        assert_eq!(r.prochain, 4);
        assert!(RouteActive::depuis(&PlanVol::default()).points.is_empty());
    }

    #[test]
    fn appliquer_regle_carburant_et_masse() {
        let mut sim = fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::on_ground());
        appliquer(&PlanVol { carburant_l: 80.0, passagers: 1, ..Default::default() }, &mut sim, false);
        assert!((sim.fuel_l() - 80.0).abs() < 1e-3);
        assert!((sim.aircraft.mass - 937.0).abs() < 1e-3, "{}", sim.aircraft.mass);
    }
}
