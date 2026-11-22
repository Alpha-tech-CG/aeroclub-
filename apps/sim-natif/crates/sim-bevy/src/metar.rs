//! Météo réelle : le METAR de Maya-Maya (FCBB), bulletin officiel de
//! l'aéroport mis à jour toutes les 30 min, lu sur le service public
//! aviationweather.gov (sans compte ni clé). Seul le code de la station est
//! envoyé.
//!
//! Le METAR est décodé ici (vent, rafales, visibilité, nuages, température,
//! point de rosée, QNH, phénomènes) puis traduit en réglages du jeu
//! (`meteo.rs`). Hors ligne, ou si l'option est coupée, la météo simulée reste.
//!
//! Outils : `ACADEMIE_METAR="FCBB 211600Z 21007KT …"` impose un METAR (essais
//! sans réseau) ; `ACADEMIE_METEO=…` impose une situation (pas de météo réelle).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::prelude::*;

use crate::meteo::{Ciel, Reglages};

/// Station et adresse du service.
/// Station METAR : l'aérodrome principal de la région active.
fn station() -> &'static str {
    &crate::region::r().oaci
}
const URL: &str = "https://aviationweather.gov/api/data/metar?format=raw&ids=";
/// Intervalle entre deux lectures (s).
const PERIODE_S: f32 = 15.0 * 60.0;

/// Couche nuageuse : couverture (octas) et base (ft sol).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Couche {
    pub(crate) octas: u8,
    pub(crate) base_ft: f32,
    pub(crate) cb: bool,
}

/// METAR décodé (partie « observation » : les tendances BECMG/TEMPO sont ignorées).
#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct Metar {
    pub(crate) brut: String,
    /// Direction d'où vient le vent (°) ; `None` = variable.
    pub(crate) vent_dir: Option<f32>,
    pub(crate) vent_kt: f32,
    pub(crate) rafales_kt: Option<f32>,
    pub(crate) visibilite_m: f32,
    pub(crate) couches: Vec<Couche>,
    pub(crate) temp_c: Option<f32>,
    pub(crate) rosee_c: Option<f32>,
    pub(crate) qnh_hpa: Option<f32>,
    /// Phénomènes : « TS », « RA », « SHRA », « BR », « HZ », « FG »…
    pub(crate) phenomenes: Vec<String>,
}

fn octas(code: &str) -> Option<u8> {
    Some(match code {
        "FEW" => 2,
        "SCT" => 4,
        "BKN" => 6,
        "OVC" => 8,
        _ => return None,
    })
}

/// Décode un METAR brut. `None` si ce n'est manifestement pas un METAR.
pub(crate) fn analyser(brut: &str) -> Option<Metar> {
    let brut = brut.trim().lines().next()?.trim().to_string();
    let mut m = Metar { brut: brut.clone(), visibilite_m: 10_000.0, ..Default::default() };
    let mut vent_lu = false;
    for (i, tok) in brut.split_whitespace().enumerate() {
        // Tendance : la suite n'est pas l'observation.
        if matches!(tok, "BECMG" | "TEMPO" | "NOSIG" | "RMK") {
            break;
        }
        if i < 3 && (tok == "METAR" || tok == "SPECI" || tok == station() || tok.ends_with('Z')) {
            continue;
        }
        // Vent : 21007KT, 21007G18KT, VRB03KT, 00000KT.
        if let Some(v) = tok.strip_suffix("KT") {
            if v.len() >= 5 {
                let (d, reste) = v.split_at(3);
                let (f, g) = match reste.split_once('G') {
                    Some((f, g)) => (f, g.parse::<f32>().ok()),
                    None => (reste, None),
                };
                m.vent_dir = d.parse::<f32>().ok();
                m.vent_kt = f.parse().unwrap_or(0.0);
                m.rafales_kt = g;
                vent_lu = true;
                continue;
            }
        }
        // Visibilité : 4 chiffres (m), 9999 = 10 km ou plus ; CAVOK.
        if tok == "CAVOK" {
            m.visibilite_m = 10_000.0;
            continue;
        }
        if tok.len() == 4 && tok.chars().all(|c| c.is_ascii_digit()) && vent_lu && m.couches.is_empty() {
            m.visibilite_m = tok.parse().unwrap_or(10_000.0);
            continue;
        }
        // Nuages : SCT013, FEW030CB, BKN020TCU, OVC008.
        if tok.len() >= 6 {
            if let Some(o) = octas(&tok[..3]) {
                if let Ok(h) = tok[3..6].parse::<f32>() {
                    m.couches.push(Couche { octas: o, base_ft: h * 100.0, cb: tok.ends_with("CB") || tok.ends_with("TCU") });
                    continue;
                }
            }
        }
        // Température / rosée : 30/22, M01/M03.
        if let Some((t, r)) = tok.split_once('/') {
            let lire = |s: &str| s.strip_prefix('M').map_or_else(|| s.parse::<f32>().ok(), |x| x.parse::<f32>().ok().map(|v| -v));
            if let (Some(t), Some(r)) = (lire(t), lire(r)) {
                m.temp_c = Some(t);
                m.rosee_c = Some(r);
                continue;
            }
        }
        // QNH : Q1010 (hPa) ou A2992 (pouces).
        if let Some(q) = tok.strip_prefix('Q').and_then(|q| q.parse::<f32>().ok()) {
            m.qnh_hpa = Some(q);
            continue;
        }
        if let Some(a) = tok.strip_prefix('A').and_then(|a| a.parse::<f32>().ok()) {
            m.qnh_hpa = Some(a / 100.0 * 33.8639);
            continue;
        }
        // Phénomènes : -RA, +TSRA, SHRA, BR, HZ, FG, DZ, VCTS…
        let p = tok.trim_start_matches(['-', '+']).trim_start_matches("VC");
        if ["TS", "RA", "SH", "DZ", "BR", "HZ", "FG", "DU", "SA"].iter().any(|x| p.starts_with(x)) {
            m.phenomenes.push(p.to_string());
        }
    }
    vent_lu.then_some(m)
}

impl Metar {
    fn a(&self, debut: &str) -> bool {
        self.phenomenes.iter().any(|p| p.starts_with(debut) || p.contains(debut))
    }

    /// Couverture la plus forte (octas).
    fn octas_max(&self) -> u8 {
        self.couches.iter().map(|c| c.octas).max().unwrap_or(0)
    }

    /// Situation du jeu la plus proche.
    pub(crate) fn ciel(&self) -> Ciel {
        if self.a("TS") {
            Ciel::Orageux
        } else if self.a("FG") || self.visibilite_m < 1_000.0 {
            Ciel::Brouillard
        } else if self.a("BR") || self.a("HZ") || self.a("DU") || self.visibilite_m < 8_000.0 {
            Ciel::Brume
        } else if self.octas_max() >= 6 || self.a("RA") || self.a("DZ") {
            Ciel::Nuageux
        } else {
            Ciel::Beau
        }
    }

    /// Réglages du jeu : ceux de la situation la plus proche, précisés par
    /// les valeurs réelles (vent, visibilité, nuages, pluie).
    pub(crate) fn reglages(&self) -> Reglages {
        let mut r = self.ciel().reglages();
        let dir = self.vent_dir.unwrap_or(r.vent.0);
        r.vent = (dir, self.vent_kt);
        if let Some(g) = self.rafales_kt {
            r.turbulence = (r.turbulence + (g - self.vent_kt).max(0.0) / 25.0).min(1.0);
        }
        // 9999 = « 10 km ou plus » : par beau temps on voit bien plus loin.
        r.visibilite_m = if self.visibilite_m >= 9_999.0 { r.visibilite_m.max(15_000.0) } else { self.visibilite_m.max(300.0) };
        if let Some(c) = self.couches.iter().min_by(|a, b| a.base_ft.total_cmp(&b.base_ft)) {
            r.base_m = c.base_ft * 0.3048;
        }
        let o = self.octas_max();
        if o > 0 {
            r.couverture = o as f32 / 8.0;
            r.voile = r.voile.max(match o {
                0..=4 => 0.0,
                5..=7 => 0.3,
                _ => 0.6,
            });
        } else if self.couches.is_empty() {
            r.couverture = 0.0;
        }
        r.plafond_m = self.couches.iter().filter(|c| c.octas >= 8).map(|c| c.base_ft * 0.3048).reduce(f32::min).or(r.plafond_m);
        r.cumulonimbus = r.cumulonimbus || self.couches.iter().any(|c| c.cb);
        r.pluie = self.a("RA") || self.a("DZ") || self.a("TS") && r.pluie;
        r
    }

    /// Humidité relative (0..1) d'après température et point de rosée.
    pub(crate) fn humidite(&self) -> Option<f32> {
        let (t, d) = (self.temp_c?, self.rosee_c?);
        let es = |x: f32| 6.1078 * 10f32.powf(7.5 * x / (x + 237.3));
        Some((es(d) / es(t)).clamp(0.05, 1.0))
    }

    /// Lecture façon ATIS, pour l'annonce et la radio.
    pub(crate) fn en_clair(&self) -> String {
        let vent = match (self.vent_dir, self.vent_kt) {
            (_, k) if k < 1.0 => "vent calme".to_string(),
            (None, k) => format!("vent variable {k:.0} kt"),
            (Some(d), k) => format!("vent {d:03.0}° {k:.0} kt{}", self.rafales_kt.map(|g| format!(" rafales {g:.0}")).unwrap_or_default()),
        };
        let vis = if self.visibilite_m >= 9_999.0 { "visibilité 10 km et plus".to_string() } else { format!("visibilité {:.0} m", self.visibilite_m) };
        let nuages = if self.couches.is_empty() {
            "pas de nuages significatifs".to_string()
        } else {
            self.couches
                .iter()
                .map(|c| {
                    let n = match c.octas {
                        0..=2 => "quelques",
                        3..=4 => "épars",
                        5..=7 => "fragmentés",
                        _ => "couvert",
                    };
                    format!("{n} {:.0} ft{}", c.base_ft, if c.cb { " (cumulonimbus)" } else { "" })
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let t = self.temp_c.map(|t| format!(", {t:.0} °C")).unwrap_or_default();
        let q = self.qnh_hpa.map(|q| format!(", QNH {q:.0}")).unwrap_or_default();
        format!("{vent}, {vis}, {nuages}{t}{q}")
    }
}

/// Dernier METAR reçu, partagé avec le fil de lecture réseau.
#[derive(Resource, Clone, Default)]
pub(crate) struct MetarRecu(pub(crate) Arc<Mutex<Option<Metar>>>);

pub(crate) struct MetarPlugin;

impl Plugin for MetarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MetarRecu>().add_systems(Update, lire_periodiquement);
    }
}

/// Lit le METAR au démarrage puis toutes les 15 min, dans un fil à part (le
/// jeu ne se bloque jamais sur le réseau). Rien n'est lu si l'option est coupée.
fn lire_periodiquement(time: Res<Time<Real>>, opts: Res<crate::pages::GameOptions>, recu: Res<MetarRecu>, mut attente: Local<Option<f32>>) {
    if !opts.meteo_reelle || std::env::var("ACADEMIE_METEO").is_ok() {
        return;
    }
    let reste = attente.get_or_insert(0.0);
    *reste -= time.delta_secs();
    if *reste > 0.0 {
        return;
    }
    *reste = PERIODE_S;
    // Essais sans réseau : METAR imposé.
    if let Ok(m) = std::env::var("ACADEMIE_METAR") {
        if let Ok(mut r) = recu.0.lock() {
            *r = analyser(&m);
        }
        return;
    }
    let partage = recu.0.clone();
    std::thread::spawn(move || {
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).user_agent("academie-pilotage-sim").build();
        match agent.get(&format!("{URL}{}", station())).call().ok().and_then(|r| r.into_string().ok()) {
            Some(texte) => match analyser(&texte) {
                Some(m) => {
                    info!("METAR {} : {}", station(), m.brut);
                    if let Ok(mut r) = partage.lock() {
                        *r = Some(m);
                    }
                }
                None => warn!("METAR {} illisible : {texte:?}", station()),
            },
            None => info!("METAR {} injoignable : météo simulée", station()),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metar_de_maya_maya() {
        let m = analyser("METAR FCBB 211600Z 21007KT 9999 SCT013 FEW030CB 30/22 Q1010 BECMG TS").unwrap();
        assert_eq!((m.vent_dir, m.vent_kt, m.rafales_kt), (Some(210.0), 7.0, None));
        assert_eq!(m.visibilite_m, 9999.0);
        assert_eq!(m.couches, vec![Couche { octas: 4, base_ft: 1300.0, cb: false }, Couche { octas: 2, base_ft: 3000.0, cb: true }]);
        assert_eq!((m.temp_c, m.rosee_c, m.qnh_hpa), (Some(30.0), Some(22.0), Some(1010.0)));
        // « BECMG TS » est une tendance : pas d'orage observé.
        assert!(m.phenomenes.is_empty());
        assert_eq!(m.ciel(), Ciel::Beau);
        let r = m.reglages();
        assert!((r.base_m - 396.2).abs() < 1.0 && r.cumulonimbus && (r.couverture - 0.5).abs() < 1e-3);
        let h = m.humidite().unwrap();
        assert!((0.55..0.70).contains(&h), "humidité {h}");
        assert!(m.en_clair().contains("vent 210° 7 kt") && m.en_clair().contains("QNH 1010"));
    }

    #[test]
    fn orage_brouillard_rafales_et_negatifs() {
        let o = analyser("FCBB 211800Z 24015G28KT 3000 +TSRA BKN008CB OVC020 24/23 Q1012").unwrap();
        assert_eq!(o.ciel(), Ciel::Orageux);
        let r = o.reglages();
        assert!(r.pluie && r.cumulonimbus && r.turbulence > Ciel::Orageux.reglages().turbulence);
        assert!((r.visibilite_m - 3000.0).abs() < 1.0 && r.plafond_m.is_some_and(|p| (p - 609.6).abs() < 1.0));
        let f = analyser("METAR FCBB 220500Z VRB02KT 0400 FG VV002 21/21 Q1013").unwrap();
        assert_eq!(f.ciel(), Ciel::Brouillard);
        assert_eq!(f.vent_dir, None);
        let n = analyser("METAR XXXX 010000Z 36005KT CAVOK M02/M05 A2992").unwrap();
        assert_eq!((n.temp_c, n.rosee_c), (Some(-2.0), Some(-5.0)));
        assert!((n.qnh_hpa.unwrap() - 1013.2).abs() < 0.2);
        assert!(analyser("pas un metar").is_none());
    }
}
