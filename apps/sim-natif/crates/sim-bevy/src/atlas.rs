//! Atlas aéronautique de l'Afrique centrale (pays de la CEEAC) :
//!
//! - **carte des aérodromes** de chaque pays (et de toute la région), dans
//!   l'esprit des cartes « AD 1 » des AIP : frontières, côtes, fleuves, lacs,
//!   aérodromes par catégorie, quadrillage ;
//! - **VAC générée** de chaque aérodrome : pistes à l'échelle (positions et
//!   orientations réelles), tour de piste standard main gauche à 1 000 ft,
//!   fréquences, balises radio proches.
//!
//! Données libres, extraites par `tools/afrique_centrale.py` :
//! OurAirports (domaine public) et Natural Earth 1:10 m (domaine public).
//! Les cartes sont dessinées par le jeu : aucune carte officielle n'est reprise.

use std::sync::OnceLock;

use bevy::prelude::*;
use serde::Deserialize;

use crate::carte_nav::{Etiquette, Style, Toile};

// ---------------------------------------------------------------------------
// Données.
// ---------------------------------------------------------------------------
#[derive(Deserialize, Debug)]
pub(crate) struct Piste {
    pub(crate) id: String,
    pub(crate) longueur_m: f32,
    pub(crate) largeur_m: f32,
    pub(crate) revetement: String,
    pub(crate) eclairee: bool,
    /// (latitude, longitude, cap vrai) des deux extrémités (peuvent manquer).
    pub(crate) bout1: [Option<f64>; 3],
    pub(crate) bout2: [Option<f64>; 3],
}

#[derive(Deserialize, Debug)]
pub(crate) struct Frequence {
    #[serde(rename = "type")]
    pub(crate) genre: String,
    #[serde(default)]
    pub(crate) nom: Option<String>,
    pub(crate) mhz: Option<f32>,
}

#[derive(Deserialize, Debug)]
pub(crate) struct Aerodrome {
    pub(crate) ident: String,
    #[serde(default)]
    pub(crate) iata: Option<String>,
    pub(crate) nom: String,
    #[serde(default)]
    pub(crate) ville: Option<String>,
    pub(crate) pays: String,
    pub(crate) lat: f64,
    pub(crate) lon: f64,
    pub(crate) altitude_ft: Option<f32>,
    /// 3 international, 2 principal, 1 secondaire.
    pub(crate) categorie: u8,
    pub(crate) regulier: bool,
    pub(crate) pistes: Vec<Piste>,
    pub(crate) frequences: Vec<Frequence>,
}

#[derive(Deserialize, Debug)]
pub(crate) struct Balise {
    pub(crate) ident: String,
    pub(crate) nom: String,
    #[serde(rename = "type")]
    pub(crate) genre: String,
    pub(crate) frequence_khz: Option<f32>,
    pub(crate) lat: f64,
    pub(crate) lon: f64,
}

#[derive(Deserialize)]
pub(crate) struct Donnees {
    pub(crate) aerodromes: Vec<Aerodrome>,
    pub(crate) balises: Vec<Balise>,
}

#[derive(Deserialize)]
pub(crate) struct PaysGeo {
    #[serde(default)]
    pub(crate) iso: Option<String>,
    #[serde(default)]
    pub(crate) nom: Option<String>,
    pub(crate) anneaux: Vec<Vec<[f64; 2]>>,
}

#[derive(Deserialize)]
pub(crate) struct Fleuve {
    pub(crate) rang: u8,
    pub(crate) ligne: Vec<[f64; 2]>,
}

#[derive(Deserialize)]
pub(crate) struct Lac {
    pub(crate) anneaux: Vec<Vec<[f64; 2]>>,
}

#[derive(Deserialize)]
pub(crate) struct Geo {
    pub(crate) pays: Vec<PaysGeo>,
    pub(crate) cotes: Vec<Vec<[f64; 2]>>,
    pub(crate) fleuves: Vec<Fleuve>,
    pub(crate) lacs: Vec<Lac>,
}

pub(crate) fn donnees() -> &'static Donnees {
    static D: OnceLock<Donnees> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("../../../assets/regions/afrique-centrale/aerodromes.json")).expect("aerodromes.json"))
}

pub(crate) fn geo() -> &'static Geo {
    static G: OnceLock<Geo> = OnceLock::new();
    G.get_or_init(|| serde_json::from_str(include_str!("../../../assets/regions/afrique-centrale/geo.json")).expect("geo.json"))
}

/// Pays de la CEEAC, dans l'ordre de l'atlas (le premier onglet est la région entière).
pub(crate) const PAYS: [(&str, &str); 11] = [
    ("CG", "Congo"),
    ("CD", "R. D. Congo"),
    ("GA", "Gabon"),
    ("CM", "Cameroun"),
    ("CF", "Centrafrique"),
    ("TD", "Tchad"),
    ("GQ", "Guinée équatoriale"),
    ("ST", "São Tomé-et-Principe"),
    ("AO", "Angola"),
    ("RW", "Rwanda"),
    ("BI", "Burundi"),
];

/// Point (lon, lat) dans un polygone (règle pair-impair sur tous les anneaux).
fn dedans(anneaux: &[Vec<[f64; 2]>], lon: f64, lat: f64) -> bool {
    let mut c = false;
    for r in anneaux {
        let n = r.len();
        let mut j = n.wrapping_sub(1);
        for i in 0..n {
            let (a, b) = (r[i], r[j]);
            if (a[1] > lat) != (b[1] > lat) && lon < (b[0] - a[0]) * (lat - a[1]) / (b[1] - a[1]) + a[0] {
                c = !c;
            }
            j = i;
        }
    }
    c
}

/// Code ISO du pays où se trouve un point (latitude, longitude).
pub(crate) fn pays_de(lat: f64, lon: f64) -> Option<&'static str> {
    geo().pays.iter().find(|p| dedans(&p.anneaux, lon, lat)).and_then(|p| p.iso.as_deref())
}

pub(crate) fn nom_pays(iso: &str) -> &'static str {
    PAYS.iter().find(|p| p.0 == iso).map(|p| p.1).unwrap_or("")
}

/// Aérodromes d'un pays (ou de toute la région si `None`).
pub(crate) fn aerodromes_de(iso: Option<&str>) -> Vec<&'static Aerodrome> {
    donnees().aerodromes.iter().filter(|a| iso.is_none_or(|i| a.pays == i)).collect()
}

pub(crate) fn aerodrome(ident: &str) -> Option<&'static Aerodrome> {
    donnees().aerodromes.iter().find(|a| a.ident == ident)
}

// ---------------------------------------------------------------------------
// Carte des aérodromes (projection équirectangulaire corrigée de la latitude).
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug)]
pub(crate) struct Emprise {
    pub(crate) lon0: f64,
    pub(crate) lon1: f64,
    pub(crate) lat0: f64,
    pub(crate) lat1: f64,
    pub(crate) w: u32,
    pub(crate) h: u32,
}

impl Emprise {
    /// Emprise d'un pays (ou de la région) avec une marge, image d'au plus 1000 × 1300 px.
    pub(crate) fn de(iso: Option<&str>) -> Self {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in &geo().pays {
            let garde = match iso {
                Some(i) => p.iso.as_deref() == Some(i),
                None => p.iso.as_deref().is_some_and(|i| PAYS.iter().any(|q| q.0 == i)),
            };
            if !garde {
                continue;
            }
            for r in &p.anneaux {
                for q in r {
                    x0 = x0.min(q[0]);
                    x1 = x1.max(q[0]);
                    y0 = y0.min(q[1]);
                    y1 = y1.max(q[1]);
                }
            }
        }
        let m = ((x1 - x0).max(y1 - y0) * 0.06).max(0.25);
        let (x0, x1, y0, y1) = (x0 - m, x1 + m, y0 - m, y1 + m);
        let k = ((y0 + y1) / 2.0).to_radians().cos();
        let (lx, ly) = ((x1 - x0) * k, y1 - y0);
        let (w, h) = if ly / lx > 1.3 { ((1300.0 * lx / ly) as u32, 1300) } else { (1000, (1000.0 * ly / lx) as u32) };
        Self { lon0: x0, lon1: x1, lat0: y0, lat1: y1, w, h }
    }
    pub(crate) fn vers_frac(&self, lat: f64, lon: f64) -> Vec2 {
        Vec2::new(((lon - self.lon0) / (self.lon1 - self.lon0)) as f32, ((self.lat1 - lat) / (self.lat1 - self.lat0)) as f32)
    }
    fn vers_px(&self, lat: f64, lon: f64) -> Vec2 {
        self.vers_frac(lat, lon) * Vec2::new(self.w as f32, self.h as f32)
    }
}

const MER: [f32; 3] = [0.55, 0.74, 0.88];
const FOCUS: [f32; 3] = [0.95, 0.92, 0.80];
const VOISIN: [f32; 3] = [0.80, 0.85, 0.80];
const EAU: [f32; 3] = [0.42, 0.66, 0.86];
const FRONTIERE: [f32; 3] = [0.35, 0.35, 0.38];
const BLEU: [f32; 3] = [0.04, 0.16, 0.55];
const MAGENTA: [f32; 3] = [0.55, 0.03, 0.38];

/// Fond géographique commun (mer, pays, lacs, fleuves, côtes, frontières).
fn fond_geo(t: &mut Toile, px: &dyn Fn(f64, f64) -> Vec2, focus: Option<&str>, epais: f32, aplats: bool) {
    let g = geo();
    // Sans aplats (VAC) : la côte de Natural Earth (≈ 1 km de précision) n'est
    // qu'un trait indicatif, sinon une piste côtière tomberait « dans la mer ».
    for p in g.pays.iter().filter(|_| aplats) {
        let dans_ceeac = p.iso.as_deref().is_some_and(|i| PAYS.iter().any(|q| q.0 == i));
        let col = match focus {
            Some(f) if p.iso.as_deref() == Some(f) => FOCUS,
            None if dans_ceeac => FOCUS,
            _ => VOISIN,
        };
        let anneaux: Vec<Vec<Vec2>> = p.anneaux.iter().map(|r| r.iter().map(|q| px(q[1], q[0])).collect()).collect();
        t.remplir(&anneaux, col, 1.0);
    }
    for l in &g.lacs {
        let anneaux: Vec<Vec<Vec2>> = l.anneaux.iter().map(|r| r.iter().map(|q| px(q[1], q[0])).collect()).collect();
        t.remplir(&anneaux, EAU, 1.0);
    }
    for f in &g.fleuves {
        let ep = match f.rang {
            0..=2 => 3.2,
            3..=4 => 2.2,
            5..=6 => 1.5,
            _ => 1.0,
        } * epais;
        for w in f.ligne.windows(2) {
            t.trait_(px(w[0][1], w[0][0]), px(w[1][1], w[1][0]), ep, EAU, 0.95, None);
        }
    }
    for c in &g.cotes {
        for w in c.windows(2) {
            t.trait_(px(w[0][1], w[0][0]), px(w[1][1], w[1][0]), 1.4, [0.15, 0.35, 0.6], 1.0, None);
        }
    }
    for p in &g.pays {
        let fort = focus.is_some() && p.iso.as_deref() == focus;
        for r in &p.anneaux {
            for w in r.windows(2) {
                let (a, b) = (px(w[0][1], w[0][0]), px(w[1][1], w[1][0]));
                if fort {
                    t.trait_(a, b, 2.2, [0.45, 0.25, 0.1], 1.0, None);
                } else {
                    t.trait_(a, b, 1.3, FRONTIERE, 0.8, Some((7.0, 5.0)));
                }
            }
        }
    }
}

/// Symbole d'aérodrome selon la catégorie (international, principal, secondaire).
fn symbole(t: &mut Toile, c: Vec2, cat: u8, fort: bool) {
    let col = if fort { MAGENTA } else { [0.25, 0.25, 0.3] };
    match cat {
        3 => {
            t.cercle(c, 7.0, 2.2, col, 1.0, false);
            t.disque(c, 3.5, col, 1.0);
            for k in 0..4 {
                let a = k as f32 * std::f32::consts::FRAC_PI_2;
                let d = Vec2::new(a.cos(), a.sin());
                t.trait_(c + d * 7.0, c + d * 11.0, 2.0, col, 1.0, None);
            }
        }
        2 => {
            t.cercle(c, 6.0, 2.0, col, 1.0, false);
            for k in 0..4 {
                let a = k as f32 * std::f32::consts::FRAC_PI_2;
                let d = Vec2::new(a.cos(), a.sin());
                t.trait_(c + d * 6.0, c + d * 9.5, 1.8, col, 1.0, None);
            }
        }
        _ => t.cercle(c, if fort { 4.0 } else { 3.0 }, 1.5, col, 1.0, false),
    }
}

/// Image de la carte des aérodromes d'un pays (ou de la région si `None`).
pub(crate) fn carte_aerodromes(iso: Option<&str>) -> (Emprise, Vec<u8>) {
    let e = Emprise::de(iso);
    let mut t = Toile::new(e.w, e.h);
    t.tout(MER);
    let px = |lat: f64, lon: f64| e.vers_px(lat, lon);
    fond_geo(&mut t, &px, iso, if iso.is_some() { 1.0 } else { 0.7 }, true);
    // Quadrillage tous les 2° (1° pour un petit pays).
    let pas = if e.lon1 - e.lon0 < 5.0 { 1.0 } else { 2.0 };
    let mut lon = (e.lon0 / pas).ceil() * pas;
    while lon < e.lon1 {
        t.trait_(px(e.lat0, lon), px(e.lat1, lon), 0.9, [0.1, 0.55, 0.9], 0.7, None);
        lon += pas;
    }
    let mut lat = (e.lat0 / pas).ceil() * pas;
    while lat < e.lat1 {
        t.trait_(px(lat, e.lon0), px(lat, e.lon1), 0.9, [0.1, 0.55, 0.9], 0.7, None);
        lat += pas;
    }
    for a in &donnees().aerodromes {
        let fort = iso.is_none_or(|i| a.pays == i);
        if iso.is_none() && a.categorie < 2 && !a.regulier {
            continue;
        }
        symbole(&mut t, px(a.lat, a.lon), a.categorie, fort);
    }
    (e, t.octets())
}

/// Textes de la carte des aérodromes.
pub(crate) fn etiquettes_aerodromes(iso: Option<&str>, e: &Emprise) -> Vec<Etiquette> {
    let mut v = Vec::new();
    // Noms des pays (au centre de leur plus grand anneau, s'il est dans l'image).
    for p in &geo().pays {
        let Some(r) = p.anneaux.iter().max_by_key(|r| r.len()) else { continue };
        let (sx, sy) = r.iter().fold((0.0, 0.0), |s, q| (s.0 + q[0], s.1 + q[1]));
        let c = e.vers_frac(sy / r.len() as f64, sx / r.len() as f64);
        if c.x > 0.05 && c.x < 0.9 && c.y > 0.04 && c.y < 0.95 {
            let nom = p.iso.as_deref().map(nom_pays).filter(|n| !n.is_empty()).map(str::to_string).or_else(|| p.nom.clone()).unwrap_or_default();
            v.push(Etiquette { pos: c, texte: nom.to_uppercase(), style: Style::Lieu });
        }
    }
    let ads = aerodromes_de(iso);
    let tous = ads.len() <= 70;
    for a in &donnees().aerodromes {
        let dans = iso.is_none_or(|i| a.pays == i);
        let montrer = dans && (tous || a.categorie >= 2 || a.regulier) && (iso.is_some() || a.categorie == 3);
        if montrer {
            let nom = a.ville.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| a.nom.clone());
            v.push(Etiquette { pos: e.vers_frac(a.lat, a.lon) + Vec2::new(0.008, -0.006), texte: format!("{}\n{}", nom.to_uppercase(), a.ident), style: Style::Aerodrome });
        }
    }
    v
}

/// Aérodrome le plus proche d'un clic sur la carte (fraction de l'image), à moins de 2,5 % de la largeur.
pub(crate) fn aerodrome_clique(iso: Option<&str>, e: &Emprise, f: Vec2) -> Option<&'static Aerodrome> {
    donnees()
        .aerodromes
        .iter()
        .filter(|a| iso.is_none_or(|i| a.pays == i))
        .filter(|a| iso.is_some() || a.categorie >= 2 || a.regulier)
        .map(|a| (a, e.vers_frac(a.lat, a.lon).distance(f)))
        .filter(|(_, d)| *d < 0.025)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|x| x.0)
}

// ---------------------------------------------------------------------------
// VAC générée d'un aérodrome (repère local nord / est en mètres).
// ---------------------------------------------------------------------------
/// Demi-largeur de la VAC générée (m) et taille de l'image.
pub(crate) const VAC_DEMI_M: f32 = 8000.0;
pub(crate) const VAC_PX: u32 = 800;

fn local(a: &Aerodrome, lat: f64, lon: f64) -> [f32; 2] {
    [((lat - a.lat) * 110_574.0) as f32, ((lon - a.lon) * 111_320.0 * a.lat.to_radians().cos()) as f32]
}

/// Position dans l'image de la VAC (fraction) d'un point local (nord, est).
pub(crate) fn vac_frac(p: [f32; 2]) -> Vec2 {
    Vec2::new((p[1] + VAC_DEMI_M) / (2.0 * VAC_DEMI_M), (VAC_DEMI_M - p[0]) / (2.0 * VAC_DEMI_M))
}

/// Extrémités (nord, est) d'une piste et son cap vrai (du bout 1 vers le bout 2).
pub(crate) fn extremites(a: &Aerodrome, p: &Piste) -> ([f32; 2], [f32; 2], f32) {
    let cap = p.bout1[2].or(p.bout2[2].map(|h| (h + 180.0) % 360.0)).unwrap_or(0.0) as f32;
    match (p.bout1[0], p.bout1[1], p.bout2[0], p.bout2[1]) {
        (Some(a1), Some(o1), Some(a2), Some(o2)) => (local(a, a1, o1), local(a, a2, o2), cap),
        _ => {
            let r = cap.to_radians();
            let d = p.longueur_m.max(300.0) / 2.0;
            ([-r.cos() * d, -r.sin() * d], [r.cos() * d, r.sin() * d], cap)
        }
    }
}

/// Piste principale (la plus longue).
pub(crate) fn piste_principale(a: &Aerodrome) -> Option<&Piste> {
    a.pistes.iter().max_by(|x, y| x.longueur_m.total_cmp(&y.longueur_m))
}

/// Tour de piste standard main gauche, dans le sens du bout 1 : coins (nord, est).
pub(crate) fn tour_de_piste(a: &Aerodrome) -> Option<[[f32; 2]; 4]> {
    let p = piste_principale(a)?;
    let (d, f, cap) = extremites(a, p);
    let r = cap.to_radians();
    let ax = [r.cos(), r.sin()];
    let gauche = [r.sin(), -r.cos()];
    let ecart = 1600.0;
    let q = |o: [f32; 2], s: f32, g: f32| [o[0] + ax[0] * s + gauche[0] * g, o[1] + ax[1] * s + gauche[1] * g];
    Some([q(f, 1200.0, 0.0), q(f, 1200.0, ecart), q(d, -1200.0, ecart), q(d, -1200.0, 0.0)])
}

pub(crate) fn vac_generee(a: &Aerodrome) -> Vec<u8> {
    let mut t = Toile::new(VAC_PX, VAC_PX);
    t.tout(FOCUS);
    let k = a.lat.to_radians().cos();
    let px = |lat: f64, lon: f64| {
        let p = [((lat - a.lat) * 110_574.0) as f32, ((lon - a.lon) * 111_320.0 * k) as f32];
        vac_frac(p) * VAC_PX as f32
    };
    fond_geo(&mut t, &px, Some(&a.pays), 2.5, false);
    let pp = |p: [f32; 2]| vac_frac(p) * VAC_PX as f32;
    let m_par_px = 2.0 * VAC_DEMI_M / VAC_PX as f32;
    // Tour de piste (tiretés magenta) puis pistes (noir) par-dessus.
    if let Some(c) = tour_de_piste(a) {
        for i in 0..3 {
            t.trait_(pp(c[i]), pp(c[i + 1]), 3.0, MAGENTA, 0.9, Some((14.0, 8.0)));
        }
        if let Some(p) = piste_principale(a) {
            let (d, f, _) = extremites(a, p);
            t.trait_(pp(c[3]), pp(d), 3.0, MAGENTA, 0.9, None);
            t.trait_(pp(f), pp(c[0]), 3.0, MAGENTA, 0.9, None);
        }
    }
    for p in &a.pistes {
        let (d, f, _) = extremites(a, p);
        let dur = !p.revetement.to_ascii_uppercase().contains("GRV") && !p.revetement.to_ascii_uppercase().contains("GRS") && !p.revetement.to_ascii_lowercase().contains("lat");
        t.trait_(pp(d), pp(f), (p.largeur_m.max(25.0) / m_par_px).max(6.0), if dur { [0.08; 3] } else { [0.45, 0.35, 0.2] }, 1.0, None);
    }
    // Balises radio proches.
    for b in &donnees().balises {
        let q = local(a, b.lat, b.lon);
        if q[0].abs() < VAC_DEMI_M && q[1].abs() < VAC_DEMI_M {
            let c = pp(q);
            t.cercle(c, 9.0, 1.6, BLEU, 1.0, false);
            t.disque(c, 2.5, BLEU, 1.0);
        }
    }
    // Échelle : 0 – 1 – 2 – 3 – 4 – 5 km.
    let km = 1000.0 / m_par_px;
    let y = VAC_PX as f32 - 24.0;
    for i in 0..5 {
        let col = if i % 2 == 0 { [0.02; 3] } else { [1.0; 3] };
        t.trait_(Vec2::new(24.0 + i as f32 * km, y), Vec2::new(24.0 + (i + 1) as f32 * km, y), 6.0, col, 1.0, None);
    }
    t.octets()
}

pub(crate) fn etiquettes_vac(a: &Aerodrome) -> Vec<Etiquette> {
    let mut v = Vec::new();
    for p in &a.pistes {
        let (d, f, _) = extremites(a, p);
        let mut ids = p.id.split('/');
        let (i1, i2) = (ids.next().unwrap_or(""), ids.next().unwrap_or(""));
        // Le numéro de piste se lit au seuil, côté approche.
        let dir = [f[0] - d[0], f[1] - d[1]];
        let l = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt().max(1.0);
        let u = [dir[0] / l * 300.0, dir[1] / l * 300.0];
        v.push(Etiquette { pos: vac_frac([d[0] - u[0], d[1] - u[1]]), texte: i1.into(), style: Style::Aerodrome });
        v.push(Etiquette { pos: vac_frac([f[0] + u[0], f[1] + u[1]]), texte: i2.into(), style: Style::Aerodrome });
    }
    if let Some(c) = tour_de_piste(a) {
        let alt = a.altitude_ft.unwrap_or(0.0) + 1000.0;
        let mil = [(c[1][0] + c[2][0]) / 2.0, (c[1][1] + c[2][1]) / 2.0];
        v.push(Etiquette { pos: vac_frac(mil), texte: format!("VENT ARRIÈRE\n{alt:.0} ft QNH"), style: Style::Point });
    }
    for b in &donnees().balises {
        let q = local(a, b.lat, b.lon);
        if q[0].abs() < VAC_DEMI_M && q[1].abs() < VAC_DEMI_M {
            let f = b.frequence_khz.map(|k| if k > 2000.0 { format!("{:.2}", k / 1000.0) } else { format!("{k:.0}") }).unwrap_or_default();
            v.push(Etiquette { pos: vac_frac(q) + Vec2::new(0.015, 0.0), texte: format!("{} {} {f}", b.genre, b.ident), style: Style::Balise });
        }
    }
    v.push(Etiquette { pos: Vec2::new(24.0 / VAC_PX as f32, 1.0 - 50.0 / VAC_PX as f32), texte: "0       1       2       3       4      5 km".into(), style: Style::Echelle });
    v
}

/// Balises radio à moins de `rayon_m` d'un aérodrome (distance en NM).
pub(crate) fn balises_proches(a: &Aerodrome, rayon_m: f32) -> Vec<(&'static Balise, f32)> {
    let mut v: Vec<_> = donnees()
        .balises
        .iter()
        .map(|b| {
            let q = local(a, b.lat, b.lon);
            (b, (q[0] * q[0] + q[1] * q[1]).sqrt())
        })
        .filter(|(_, d)| *d < rayon_m)
        .map(|(b, d)| (b, d / 1852.0))
        .collect();
    v.sort_by(|x, y| x.1.total_cmp(&y.1));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn donnees_des_principaux_aerodromes() {
        let fcbb = aerodrome("FCBB").expect("Maya-Maya");
        assert_eq!(fcbb.pays, "CG");
        assert!(fcbb.pistes.iter().any(|p| p.id == "05/23" && p.longueur_m > 3000.0));
        for i in ["FCPP", "FZAA", "FOOL", "FKKD", "FEFF", "FTTJ"] {
            assert!(aerodrome(i).is_some(), "{i}");
        }
        assert!(aerodromes_de(Some("CG")).len() > 20);
    }

    #[test]
    fn pays_par_position() {
        assert_eq!(pays_de(-4.25, 15.25), Some("CG")); // Brazzaville
        assert_eq!(pays_de(-4.33, 15.31), Some("CD")); // Kinshasa
        assert_eq!(pays_de(0.39, 9.45), Some("GA")); // Libreville
    }

    #[test]
    fn piste_et_tour_de_piste_de_maya_maya() {
        let a = aerodrome("FCBB").unwrap();
        let p = piste_principale(a).unwrap();
        let (d, f, cap) = extremites(a, p);
        let l = ((f[0] - d[0]).powi(2) + (f[1] - d[1]).powi(2)).sqrt();
        assert!((l - 3300.0).abs() < 200.0, "{l}");
        assert!((cap - 50.0).abs() < 3.0, "{cap}");
        // Main gauche en 05 : vent arrière au nord-ouest.
        let c = tour_de_piste(a).unwrap();
        assert!(c[1][0] > c[0][0] && c[1][1] < c[0][1]);
    }

    #[test]
    fn cartes_dessinees() {
        let (e, img) = carte_aerodromes(Some("CG"));
        assert_eq!(img.len(), (e.w * e.h * 4) as usize);
        assert!(e.w <= 1000 && e.h <= 1300);
        assert!(!etiquettes_aerodromes(Some("CG"), &e).is_empty());
        let img = vac_generee(aerodrome("FCPP").unwrap());
        assert_eq!(img.len(), (VAC_PX * VAC_PX * 4) as usize);
        // Clic sur Pointe-Noire dans la carte du Congo.
        let a = aerodrome("FCPP").unwrap();
        assert_eq!(aerodrome_clique(Some("CG"), &e, e.vers_frac(a.lat, a.lon)).map(|x| x.ident.as_str()), Some("FCPP"));
    }
}
