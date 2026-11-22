//! ATIS de Maya-Maya : message enregistré, diffusé en boucle sur sa fréquence,
//! qui donne au pilote tout ce qu'il faut avant d'appeler le Sol ou la Tour
//! (piste, vent, visibilité, nuages, température, point de rosée, QNH).
//!
//! Construit depuis le METAR réel (`metar.rs`) quand il est disponible, sinon
//! depuis la météo simulée. Chaque nouvelle observation change la lettre
//! d'information (Alfa, Bravo, Charlie…). Le pilote annonce la lettre reçue au
//! premier contact ; s'il ne l'a pas écoutée, le contrôleur la lui rappelle.
//!
//! Fréquence propre au jeu (pas une donnée officielle de l'aéroport).

use crate::meteo::Meteo;
use crate::metar::Metar;

/// Fréquence ATIS du jeu (MHz).
pub(crate) const ATIS: f32 = 127.0;

const ALPHABET: [&str; 26] = [
    "Alfa", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "Juliett", "Kilo", "Lima", "Mike",
    "November", "Oscar", "Papa", "Quebec", "Romeo", "Sierra", "Tango", "Uniform", "Victor", "Whiskey", "X-ray", "Yankee",
    "Zulu",
];

/// Nom de la lettre d'information n (0 = Alfa).
pub(crate) fn lettre(n: u32) -> &'static str {
    ALPHABET[(n % 26) as usize]
}

/// Heure d'observation « 16 heures 00 UTC » depuis le groupe « 211600Z ».
fn heure_metar(m: &Metar) -> Option<String> {
    let g = m.brut.split_whitespace().find(|t| t.len() == 7 && t.ends_with('Z') && t[..6].chars().all(|c| c.is_ascii_digit()))?;
    Some(format!("{} heures {} UTC", &g[2..4], &g[4..6]))
}

fn nuages_metar(m: &Metar) -> String {
    if m.couches.is_empty() {
        return "pas de nuages significatifs".into();
    }
    m.couches
        .iter()
        .map(|c| {
            let n = match c.octas {
                0..=2 => "quelques nuages",
                3..=4 => "nuages épars",
                5..=7 => "nuages fragmentés",
                _ => "ciel couvert",
            };
            format!("{n} {:.0} pieds{}", c.base_ft, if c.cb { " cumulonimbus" } else { "" })
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn phenomenes(m: &Metar) -> Option<String> {
    let mots: Vec<&str> = m
        .phenomenes
        .iter()
        .filter_map(|p| {
            Some(match p.as_str() {
                x if x.starts_with("TS") => "orage",
                x if x.starts_with("SHRA") => "averses de pluie",
                x if x.starts_with("RA") => "pluie",
                x if x.starts_with("DZ") => "bruine",
                "BR" => "brume",
                "HZ" => "brume sèche",
                "FG" => "brouillard",
                _ => return None,
            })
        })
        .collect();
    (!mots.is_empty()).then(|| mots.join(", "))
}

/// Texte de l'ATIS (lettre n) : METAR réel si présent, sinon météo simulée
/// (`temp_c` et `qnh` donnés par le jeu).
pub(crate) fn message(meteo: &Meteo, n: u32, temp_c: f32, qnh: f32, piste: crate::aerodrome::Piste) -> String {
    let l = lettre(n);
    let r = meteo.reglages();
    let mut parties = vec![format!("{}, information {l}", crate::region::r().atis_entete())];
    match &meteo.reel {
        Some(m) => {
            if let Some(h) = heure_metar(m) {
                parties.push(format!("enregistrée à {h}"));
            }
            parties.push(format!("piste en service {}", piste.numero()));
            parties.push(match (m.vent_dir, m.vent_kt) {
                (_, k) if k < 1.0 => "vent calme".into(),
                (None, k) => format!("vent variable {k:.0} nœuds"),
                (Some(d), k) => format!(
                    "vent {d:03.0} degrés {k:.0} nœuds{}",
                    m.rafales_kt.map(|g| format!(", rafales {g:.0} nœuds")).unwrap_or_default()
                ),
            });
            parties.push(if m.visibilite_m >= 9_999.0 { "visibilité 10 kilomètres ou plus".into() } else { format!("visibilité {:.0} mètres", m.visibilite_m) });
            if let Some(p) = phenomenes(m) {
                parties.push(p);
            }
            parties.push(nuages_metar(m));
            if let (Some(t), Some(d)) = (m.temp_c, m.rosee_c) {
                parties.push(format!("température {t:.0}, point de rosée {d:.0}"));
            }
            parties.push(format!("QNH {:.0}", m.qnh_hpa.unwrap_or(qnh)));
        }
        None => {
            parties.push(format!("piste en service {}", piste.numero()));
            parties.push(if r.vent.1 < 1.0 { "vent calme".into() } else { format!("vent {:03.0} degrés {:.0} nœuds", r.vent.0, r.vent.1) });
            parties.push(if r.visibilite_m >= 10_000.0 { "visibilité 10 kilomètres ou plus".into() } else { format!("visibilité {:.0} mètres", r.visibilite_m) });
            if r.pluie {
                parties.push(if r.cumulonimbus { "orage".into() } else { "pluie".into() });
            }
            let base = (r.base_m * 3.280_84 / 100.0).round() * 100.0;
            parties.push(match r.couverture {
                c if c < 0.05 => "pas de nuages significatifs".into(),
                c if c < 0.3 => format!("quelques nuages {base:.0} pieds"),
                c if c < 0.6 => format!("nuages épars {base:.0} pieds"),
                c if c < 0.95 => format!("nuages fragmentés {base:.0} pieds"),
                _ => format!("ciel couvert {base:.0} pieds"),
            });
            parties.push(format!("température {temp_c:.0}"));
            parties.push(format!("QNH {qnh:.0}"));
        }
    }
    parties.push(format!("accusez réception de l'information {l} au premier contact"));
    // Une phrase par élément, avec sa majuscule.
    let majuscule = |p: &String| {
        let mut c = p.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    };
    let mut t = parties.iter().map(majuscule).collect::<Vec<_>>().join(". ");
    t.push('.');
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atis_depuis_le_metar_reel() {
        let m = crate::metar::analyser("METAR FCBB 211600Z 21007KT 9999 SCT013 FEW030CB 30/22 Q1010 BECMG TS").unwrap();
        let mut meteo = Meteo::default();
        meteo.reel = Some(m);
        let t = message(&meteo, 2, 0.0, 1013.0, crate::aerodrome::Piste::P05);
        for attendu in [
            "information Charlie",
            "Enregistrée à 16 heures 00 UTC",
            "Piste en service 05",
            "Vent 210 degrés 7 nœuds",
            "Visibilité 10 kilomètres ou plus",
            "Nuages épars 1300 pieds, quelques nuages 3000 pieds cumulonimbus",
            "Température 30, point de rosée 22",
            "QNH 1010",
            "Accusez réception de l'information Charlie",
        ] {
            assert!(t.contains(attendu), "« {attendu} » absent de : {t}");
        }
    }

    #[test]
    fn atis_simule_et_lettres() {
        let t = message(&Meteo::default(), 0, 29.6, 1012.0, crate::aerodrome::Piste::P23);
        assert!(t.contains("Piste en service 23"));
        assert!(t.contains("information Alfa") && t.contains("Température 30") && t.contains("QNH 1012"));
        assert_eq!(lettre(25), "Zulu");
        assert_eq!(lettre(26), "Alfa");
    }
}
