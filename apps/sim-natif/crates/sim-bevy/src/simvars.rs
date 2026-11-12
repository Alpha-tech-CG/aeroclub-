//! Bus de variables de la simulation (équivalent simplifié des « SimVars » de
//! MSFS, voir `docs/etude-msfs2020.md` §2.2).
//!
//! Après chaque pas de simulation, `publish_simvars` recopie l'état de `fdm` et
//! des commandes dans un registre de variables **nommées avec leur unité**.
//! Le HUD, les instruments, le son et (plus tard) le poste instructeur ou un
//! enregistreur de vol lisent ce même registre au lieu d'aller chercher chacun
//! dans `fdm` : un seul endroit fait les conversions d'unités, et ajouter un
//! lecteur ne demande pas de toucher au modèle de vol.
//!
//! Dans l'autre sens, les actions du pilote passent par l'événement
//! `SimCommand` (voir `input.rs`), appliqué par `flight::apply_commands`.

use std::collections::BTreeMap;

use bevy::prelude::*;

use crate::flight::{FlightInput, Landing, Sim};

const MS_TO_KT: f64 = 1.943_844;
const M_TO_FT: f64 = 3.280_84;
const MS_TO_FPM: f64 = 196.850_4;

/// Catalogue des variables publiées : (nom, unité, description).
pub(crate) const CATALOGUE: &[(&str, &str, &str)] = &[
    ("avion.vitesse_air", "kt", "vitesse-air (vent relatif)"),
    ("avion.altitude_indiquee", "ft", "altitude lue à l'altimètre (selon le calage QNH)"),
    ("avion.altitude_vraie", "ft", "altitude réelle au-dessus du niveau de la mer"),
    ("avion.vario", "ft/min", "vitesse verticale (+ = montée)"),
    ("avion.cap", "deg", "cap vrai (0 = Nord)"),
    ("avion.assiette", "deg", "assiette longitudinale (+ = nez haut)"),
    ("avion.inclinaison", "deg", "inclinaison latérale (+ = à droite)"),
    ("avion.incidence", "deg", "incidence de l'aile"),
    ("avion.au_sol", "bool", "roues au contact du sol"),
    ("avion.decrochage", "bool", "aile décrochée (en vol seulement)"),
    ("avion.effet_de_sol", "ratio", "facteur de traînée induite (1 = loin du sol)"),
    ("position.nord", "m", "position Nord par rapport au centre de la piste"),
    ("position.est", "m", "position Est par rapport au centre de la piste"),
    ("commande.gaz", "%", "manette des gaz"),
    ("commande.volets", "%", "braquage des volets"),
    ("commande.train_sorti", "bool", "train d'atterrissage sorti"),
    ("commande.frein_parking", "bool", "frein de parking serré"),
    ("commande.trim", "%", "compensateur de profondeur (+ = cabreur)"),
    ("commande.vue_cockpit", "bool", "vue intérieure"),
    ("moteur.puissance", "ratio", "puissance disponible (0 = panne)"),
    ("carburant.litres", "L", "carburant restant"),
    ("carburant.pourcent", "%", "carburant restant (part de la capacité)"),
    ("carburant.panne_seche", "bool", "moteur privé de carburant (réservoirs vides, robinet fermé ou sur un réservoir vide)"),
    ("carburant.gauche", "L", "réservoir d'aile gauche"),
    ("carburant.droite", "L", "réservoir d'aile droit"),
    ("carburant.selecteur", "enum", "robinet carburant : 0 BOTH, 1 LEFT, 2 RIGHT, 3 OFF"),
    ("elec.sous_tension", "bool", "bus électrique alimenté"),
    ("elec.batterie", "%", "charge de la batterie"),
    ("elec.alternateur", "bool", "alternateur en charge"),
    ("givre.quantite", "%", "givre accumulé sur la cellule"),
    ("givre.conditions", "bool", "dans une couche givrante"),
    ("meteo.vent_vitesse", "kt", "vent moyen à l'altitude de l'avion"),
    ("meteo.vent_direction", "deg", "direction d'où vient le vent"),
    ("altimetre.qnh", "hPa", "calage altimétrique"),
    ("atterrissage.dernier_taux", "ft/min", "taux de chute au dernier poser (-1 = aucun)"),
];

/// Registre des variables (nom → valeur). Les booléens valent 0 ou 1.
#[derive(Resource, Default)]
pub(crate) struct SimVars {
    values: BTreeMap<&'static str, f64>,
}

impl SimVars {
    pub(crate) fn set(&mut self, name: &'static str, value: f64) {
        debug_assert!(CATALOGUE.iter().any(|(n, _, _)| *n == name), "variable non déclarée : {name}");
        self.values.insert(name, value);
    }

    /// Valeur d'une variable (0 si elle n'a pas encore été publiée).
    pub(crate) fn get(&self, name: &str) -> f64 {
        self.values.get(name).copied().unwrap_or(0.0)
    }

    pub(crate) fn flag(&self, name: &str) -> bool {
        self.get(name) > 0.5
    }
}

fn b(v: bool) -> f64 {
    if v {
        1.0
    } else {
        0.0
    }
}

/// Recopie l'état de la simulation dans le registre (après chaque pas fixe).
pub(crate) fn publish_simvars(sim: Res<Sim>, input: Res<FlightInput>, landing: Res<Landing>, mut vars: ResMut<SimVars>) {
    let s = &sim.0;
    let st = &s.state;
    let t = &s.telemetry;
    let pos = st.position_arr();

    vars.set("avion.vitesse_air", t.airspeed as f64 * MS_TO_KT);
    vars.set("avion.altitude_indiquee", s.indicated_altitude() as f64 * M_TO_FT);
    vars.set("avion.altitude_vraie", st.altitude() as f64 * M_TO_FT);
    vars.set("avion.vario", st.vertical_speed() as f64 * MS_TO_FPM);
    vars.set("avion.cap", st.heading_deg() as f64);
    vars.set("avion.assiette", st.pitch_deg() as f64);
    vars.set("avion.inclinaison", st.roll_deg() as f64);
    vars.set("avion.incidence", (t.alpha as f64).to_degrees());
    vars.set("avion.au_sol", b(t.on_ground));
    vars.set("avion.decrochage", b(t.stalled));
    vars.set("avion.effet_de_sol", t.ground_effect as f64);
    vars.set("position.nord", pos[0] as f64);
    vars.set("position.est", pos[1] as f64);

    vars.set("commande.gaz", input.throttle as f64 * 100.0);
    vars.set("commande.volets", input.flaps as f64 * 100.0);
    vars.set("commande.train_sorti", b(input.gear_down));
    vars.set("commande.frein_parking", b(input.parking));
    vars.set("commande.trim", s.trim() as f64 * 100.0);
    vars.set("commande.vue_cockpit", b(input.cockpit_view));

    vars.set("moteur.puissance", t.engine_power as f64);
    vars.set("carburant.litres", s.fuel_l() as f64);
    vars.set("carburant.pourcent", s.fuel_fraction() as f64 * 100.0);
    vars.set("carburant.panne_seche", b(t.out_of_fuel));
    vars.set("carburant.gauche", s.fuel_tanks[0] as f64);
    vars.set("carburant.droite", s.fuel_tanks[1] as f64);
    vars.set("carburant.selecteur", selector_code(s.fuel_selector));
    vars.set("elec.sous_tension", b(t.electrical_on));
    vars.set("elec.batterie", t.battery as f64 * 100.0);
    vars.set("elec.alternateur", b(t.alternator_on));
    vars.set("givre.quantite", t.ice as f64 * 100.0);
    vars.set("givre.conditions", b(s.icing_rate() > 0.0));
    vars.set("meteo.vent_vitesse", s.wind_speed() as f64 * MS_TO_KT);
    vars.set("meteo.vent_direction", s.wind_bearing_from_deg() as f64);
    vars.set("altimetre.qnh", s.qnh_set() as f64);
    vars.set("atterrissage.dernier_taux", landing.last_sink_fpm.map(|v| v as f64).unwrap_or(-1.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_du_catalogue_uniques() {
        let mut names: Vec<_> = CATALOGUE.iter().map(|(n, _, _)| *n).collect();
        names.sort();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len(), "nom de variable en double dans le catalogue");
    }
}

/// Code numérique du robinet carburant pour le bus de variables.
pub(crate) fn selector_code(s: fdm::FuelSelector) -> f64 {
    match s {
        fdm::FuelSelector::Both => 0.0,
        fdm::FuelSelector::Left => 1.0,
        fdm::FuelSelector::Right => 2.0,
        fdm::FuelSelector::Off => 3.0,
    }
}

/// Libellé du robinet à partir de son code (inverse de `selector_code`).
pub(crate) fn selector_label(code: f64) -> &'static str {
    match code as i32 {
        1 => "LEFT",
        2 => "RIGHT",
        3 => "OFF",
        _ => "BOTH",
    }
}
