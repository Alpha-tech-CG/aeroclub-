//! Cartes aéronautiques du jeu, dessinées à partir des données de la région
//! (toutes libres : relief du jeu, eau et routes OpenStreetMap, aérodrome OSM) :
//!
//! - **carte de navigation** de la région de Brazzaville (48 × 36 km), dans
//!   l'esprit d'une carte OACI VFR : teintes hypsométriques et estompage,
//!   fleuve, agglomérations (jaune), routes principales, espaces aériens (CTR
//!   de Brazzaville, zone interdite de Kinshasa), aérodromes, VOR et NDB,
//!   points de report VFR, quadrillage, et la route du plan de vol ;
//! - **carte d'approche à vue (VAC)** de Maya-Maya : piste, voies de
//!   circulation, tour de piste, points d'entrée et de sortie.
//!
//! Le dessin (raster) est fait ici ; les textes de la carte sont posés par
//! l'interface (`etiquettes`), pour rester nets.

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::aerodrome::{rwy_center_e, rwy_center_n, rwy_hdg_deg, rwy_len, rwy_width};
use crate::plan_vol::{CTR_RAYON_M, POINTS, ZONES};
use crate::region::{geo_to_local, shore_distance, region_e, region_n};

/// Emprise d'une carte (m, repère nord/est) et taille de l'image (px).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Vue {
    pub(crate) e0: f32,
    pub(crate) e1: f32,
    pub(crate) n0: f32,
    pub(crate) n1: f32,
    pub(crate) w: u32,
    pub(crate) h: u32,
}

/// Carte de navigation : la CTR de Brazzaville et ses abords, 70 × 58 km
/// (50 m par pixel). Au-delà du monde 3D, l'eau vient de Natural Earth.
pub(crate) const NAV: Vue = Vue { e0: -30_000.0, e1: 40_000.0, n0: -26_000.0, n1: 32_000.0, w: 1400, h: 1160 };
/// Carte VAC : 12 × 12 km autour de la piste (15 m par pixel).
pub(crate) fn vac() -> Vue {
    Vue {
        e0: rwy_center_e() - 6000.0,
        e1: rwy_center_e() + 6000.0,
        n0: rwy_center_n() - 6000.0,
        n1: rwy_center_n() + 6000.0,
        w: 800,
        h: 800,
    }
}

impl Vue {
    /// (nord, est) → position dans l'image, en fraction (0..1, origine en haut à gauche).
    pub(crate) fn vers_frac(&self, p: [f32; 2]) -> Vec2 {
        Vec2::new((p[1] - self.e0) / (self.e1 - self.e0), (self.n1 - p[0]) / (self.n1 - self.n0))
    }
    /// Position dans l'image (fraction) → (nord, est).
    pub(crate) fn depuis_frac(&self, f: Vec2) -> [f32; 2] {
        [self.n1 - f.y * (self.n1 - self.n0), self.e0 + f.x * (self.e1 - self.e0)]
    }
    fn vers_px(&self, p: [f32; 2]) -> Vec2 {
        self.vers_frac(p) * Vec2::new(self.w as f32, self.h as f32)
    }
    fn m_par_px(&self) -> f32 {
        (self.e1 - self.e0) / self.w as f32
    }
}

// ---------------------------------------------------------------------------
// Toile de dessin (RGBA flottant, puis sRGB 8 bits).
// ---------------------------------------------------------------------------
pub(crate) struct Toile {
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
}

impl Toile {
    pub(crate) fn new(w: u32, h: u32) -> Self {
        Self { w: w as usize, h: h as usize, px: vec![[1.0; 3]; (w * h) as usize] }
    }
    pub(crate) fn melanger(&mut self, x: i32, y: i32, c: [f32; 3], a: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || a <= 0.0 {
            return;
        }
        let p = &mut self.px[y as usize * self.w + x as usize];
        for k in 0..3 {
            p[k] = p[k] * (1.0 - a) + c[k] * a;
        }
    }
    /// Disque plein antialiasé.
    pub(crate) fn disque(&mut self, c: Vec2, r: f32, col: [f32; 3], a: f32) {
        let (x0, x1) = (((c.x - r - 1.0).floor() as i32).max(0), ((c.x + r + 1.0).ceil() as i32).min(self.w as i32 - 1));
        let (y0, y1) = (((c.y - r - 1.0).floor() as i32).max(0), ((c.y + r + 1.0).ceil() as i32).min(self.h as i32 - 1));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5).distance(c);
                self.melanger(x, y, col, a * (r + 0.5 - d).clamp(0.0, 1.0));
            }
        }
    }
    /// Trait épais antialiasé (option pointillé : longueurs trait / blanc en px).
    pub(crate) fn trait_(&mut self, a: Vec2, b: Vec2, ep: f32, col: [f32; 3], alpha: f32, pointille: Option<(f32, f32)>) {
        let d = b - a;
        let l = d.length().max(1e-3);
        // Boîte englobante limitée à l'image (les segments peuvent sortir très loin).
        let (x0, x1) = (((a.x.min(b.x) - ep - 1.0).floor() as i32).max(0), ((a.x.max(b.x) + ep + 1.0).ceil() as i32).min(self.w as i32 - 1));
        let (y0, y1) = (((a.y.min(b.y) - ep - 1.0).floor() as i32).max(0), ((a.y.max(b.y) + ep + 1.0).ceil() as i32).min(self.h as i32 - 1));
        if x0 > x1 || y0 > y1 {
            return;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let t = ((p - a).dot(d) / (l * l)).clamp(0.0, 1.0);
                if let Some((on, off)) = pointille {
                    if (t * l) % (on + off) > on {
                        continue;
                    }
                }
                let dist = p.distance(a + d * t);
                self.melanger(x, y, col, alpha * (ep / 2.0 + 0.5 - dist).clamp(0.0, 1.0));
            }
        }
    }
    pub(crate) fn cercle(&mut self, c: Vec2, r: f32, ep: f32, col: [f32; 3], alpha: f32, pointille: bool) {
        let n = (r * 0.8).max(24.0) as usize;
        for i in 0..n {
            if pointille && i % 2 == 1 {
                continue;
            }
            let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / n as f32 * std::f32::consts::TAU;
            self.trait_(c + Vec2::new(a0.sin(), -a0.cos()) * r, c + Vec2::new(a1.sin(), -a1.cos()) * r, ep, col, alpha, None);
        }
    }
    pub(crate) fn triangle(&mut self, c: Vec2, r: f32, col: [f32; 3], plein: bool) {
        let p: Vec<Vec2> = (0..3)
            .map(|k| {
                let a = k as f32 * std::f32::consts::TAU / 3.0;
                c + Vec2::new(a.sin(), -a.cos()) * r
            })
            .collect();
        if plein {
            let (x0, x1) = ((c.x - r - 1.0) as i32, (c.x + r + 1.0) as i32);
            let (y0, y1) = ((c.y - r - 1.0) as i32, (c.y + r + 1.0) as i32);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let dedans = (0..3).all(|k| {
                        let (a, b) = (p[k], p[(k + 1) % 3]);
                        (b - a).perp_dot(q - a) >= 0.0
                    });
                    if dedans {
                        self.melanger(x, y, col, 1.0);
                    }
                }
            }
        }
        for k in 0..3 {
            self.trait_(p[k], p[(k + 1) % 3], 1.6, col, 1.0, None);
        }
    }
    /// Remplit toute la toile d'une couleur.
    pub(crate) fn tout(&mut self, c: [f32; 3]) {
        self.px.iter_mut().for_each(|p| *p = c);
    }
    /// Remplit un polygone (plusieurs anneaux, règle pair-impair), balayage par ligne.
    pub(crate) fn remplir(&mut self, anneaux: &[Vec<Vec2>], c: [f32; 3], a: f32) {
        let (mut y0, mut y1) = (f32::MAX, f32::MIN);
        for r in anneaux {
            for p in r {
                y0 = y0.min(p.y);
                y1 = y1.max(p.y);
            }
        }
        let (y0, y1) = (y0.max(0.0) as usize, (y1.min(self.h as f32 - 1.0)).max(0.0) as usize);
        if y0 > y1 {
            return;
        }
        let mut xs: Vec<f32> = Vec::new();
        for y in y0..=y1 {
            let yc = y as f32 + 0.5;
            xs.clear();
            for r in anneaux {
                let n = r.len();
                for i in 0..n {
                    let (p, q) = (r[i], r[(i + 1) % n]);
                    if (p.y > yc) != (q.y > yc) {
                        xs.push(p.x + (yc - p.y) / (q.y - p.y) * (q.x - p.x));
                    }
                }
            }
            xs.sort_by(|a, b| a.total_cmp(b));
            for k in xs.chunks(2) {
                if k.len() < 2 {
                    break;
                }
                let (x0, x1) = (k[0].max(0.0).round() as i32, k[1].min(self.w as f32).round() as i32);
                for x in x0..x1 {
                    self.melanger(x, y as i32, c, a);
                }
            }
        }
    }
    pub(crate) fn octets(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.w * self.h * 4);
        for p in &self.px {
            for k in 0..3 {
                v.push((p[k].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8);
            }
            v.push(255);
        }
        v
    }
}

// Couleurs (linéaires) inspirées des cartes VFR.
const EAU: [f32; 3] = [0.42, 0.66, 0.86];
const RIVE: [f32; 3] = [0.10, 0.30, 0.62];
const VILLE: [f32; 3] = [0.98, 0.80, 0.18];
const ROUTE: [f32; 3] = [0.62, 0.10, 0.06];
const BLEU_OACI: [f32; 3] = [0.04, 0.16, 0.55];
const MAGENTA: [f32; 3] = [0.62, 0.04, 0.42];
const ROUGE: [f32; 3] = [0.75, 0.04, 0.04];
const NOIR: [f32; 3] = [0.02, 0.02, 0.03];

/// Teinte hypsométrique (vert en bas, ocre en haut).
fn teinte(h: f32) -> [f32; 3] {
    let stops: [(f32, [f32; 3]); 4] = [
        (275.0, [0.66, 0.80, 0.56]),
        (310.0, [0.74, 0.83, 0.58]),
        (345.0, [0.82, 0.82, 0.60]),
        (380.0, [0.84, 0.76, 0.56]),
    ];
    for w in stops.windows(2) {
        if h <= w[1].0 {
            let t = ((h - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0);
            return [0, 1, 2].map(|k| w[0].1[k] + (w[1].1[k] - w[0].1[k]) * t);
        }
    }
    stops[3].1
}

/// Fond : relief estompé, eau, agglomérations, routes, quadrillage.
fn fond(v: &Vue, detail: bool) -> Toile {
    let mut t = Toile::new(v.w, v.h);
    let m = v.m_par_px();
    // Relief et eau.
    for y in 0..v.h as usize {
        for x in 0..v.w as usize {
            let p = v.depuis_frac(Vec2::new((x as f32 + 0.5) / v.w as f32, (y as f32 + 0.5) / v.h as f32));
            let s = shore_distance(p[0], p[1]);
            let c = if s < 0.0 {
                EAU
            } else {
                let h = |n: f32, e: f32| crate::world::terrain_height(n, e);
                let (hn, he) = (h(p[0] + m, p[1]) - h(p[0] - m, p[1]), h(p[0], p[1] + m) - h(p[0], p[1] - m));
                // Estompage : lumière venant du nord-ouest.
                let ombre = (1.0 + (hn - he) * 0.25 / m).clamp(0.92, 1.05);
                teinte(h(p[0], p[1])).map(|k| k * ombre)
            };
            t.px[y * v.w as usize + x] = c;
            // Rive soulignée.
            if s.abs() < m * 0.9 {
                t.melanger(x as i32, y as i32, RIVE, 0.8);
            }
        }
    }
    // Hors de la grille d'eau du monde 3D : lacs et fleuves de Natural Earth.
    let garde = t.px.clone();
    let geo_px = |lat: f64, lon: f64| {
        let (n, e) = geo_to_local(lat, lon);
        v.vers_px([n, e])
    };
    let g = crate::atlas::geo();
    for l in &g.lacs {
        let anneaux: Vec<Vec<Vec2>> = l.anneaux.iter().map(|r| r.iter().map(|q| geo_px(q[1], q[0])).collect()).collect();
        t.remplir(&anneaux, EAU, 1.0);
    }
    for f in &g.fleuves {
        let ep = (900.0 / m).max(2.0) * if f.rang <= 3 { 1.0 } else { 0.4 };
        for w in f.ligne.windows(2) {
            t.trait_(geo_px(w[0][1], w[0][0]), geo_px(w[1][1], w[1][0]), ep, EAU, 1.0, None);
        }
    }
    for y in 0..v.h as usize {
        for x in 0..v.w as usize {
            let p = v.depuis_frac(Vec2::new((x as f32 + 0.5) / v.w as f32, (y as f32 + 0.5) / v.h as f32));
            let dans = p[0] > region_n()[0] && p[0] < region_n()[1] && p[1] > region_e()[0] && p[1] < region_e()[1];
            if dans {
                t.px[y * v.w as usize + x] = garde[y * v.w as usize + x];
            }
        }
    }
    // Agglomérations : densité des rues (OpenStreetMap) lissée.
    let voies = crate::trafic::lire_routes(crate::trafic::routes());
    let cell = 250.0;
    let (gw, gh) = (((v.e1 - v.e0) / cell) as usize + 1, ((v.n1 - v.n0) / cell) as usize + 1);
    let mut dens = vec![0.0f32; gw * gh];
    for voie in &voies {
        for w in voie.pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let n = (a.distance(b) / 50.0).ceil().max(1.0) as usize;
            for k in 0..n {
                let q = a.lerp(b, (k as f32 + 0.5) / n as f32);
                let (i, j) = (((q.x - v.e0) / cell) as isize, ((v.n1 - q.y) / cell) as isize);
                if i >= 0 && j >= 0 && (i as usize) < gw && (j as usize) < gh {
                    dens[j as usize * gw + i as usize] += a.distance(b) / n as f32;
                }
            }
        }
    }
    for y in 0..v.h as usize {
        for x in 0..v.w as usize {
            let (fx, fy) = ((x as f32 * m) / cell, (y as f32 * m) / cell);
            let (i, j) = (fx as usize, fy as usize);
            if i + 1 >= gw || j + 1 >= gh {
                continue;
            }
            let (ax, ay) = (fx - i as f32, fy - j as f32);
            let d = |i: usize, j: usize| dens[j * gw + i];
            let val = (d(i, j) * (1.0 - ax) + d(i + 1, j) * ax) * (1.0 - ay) + (d(i, j + 1) * (1.0 - ax) + d(i + 1, j + 1) * ax) * ay;
            // ~ 2 km de rues par maille de 250 m : tissu urbain dense.
            let a = ((val - 700.0) / 1300.0).clamp(0.0, 0.7);
            if a > 0.0 && t.px[y * v.w as usize + x] != EAU {
                t.melanger(x as i32, y as i32, VILLE, a);
            }
        }
    }
    // Routes : principales (et secondaires sur la VAC).
    for voie in &voies {
        let (ep, a) = match voie.classe {
            0 => (if detail { 2.6 } else { 1.8 }, 0.95),
            1 => (if detail { 1.8 } else { 1.1 }, 0.8),
            2 if detail => (1.2, 0.6),
            _ => continue,
        };
        for w in voie.pts.windows(2) {
            let (a2, b2) = (v.vers_px([w[0].y, w[0].x]), v.vers_px([w[1].y, w[1].x]));
            t.trait_(a2, b2, ep, ROUTE, a, None);
        }
    }
    // Quadrillage tous les 0,05° (≈ 5,5 km) sur la carte de navigation.
    if !detail {
        let mut lat = -4.40;
        while lat <= -4.05 {
            let (n, _) = geo_to_local(lat, 15.25306);
            t.trait_(v.vers_px([n, v.e0]), v.vers_px([n, v.e1]), 0.8, BLEU_OACI, 0.45, None);
            lat += 0.05;
        }
        let mut lon = 15.15;
        while lon <= 15.56 {
            let (_, e) = geo_to_local(-4.25167, lon);
            t.trait_(v.vers_px([v.n0, e]), v.vers_px([v.n1, e]), 0.8, BLEU_OACI, 0.45, None);
            lon += 0.05;
        }
    }
    t
}

/// Aérodromes, espaces aériens, balises, points de report.
fn aeronautique(t: &mut Toile, v: &Vue, detail: bool) {
    let m = v.m_par_px();
    let c = v.vers_px([0.0, 0.0]);
    let vor = v.vers_px(crate::instruments::VOR_NE);
    // CTR de Brazzaville (classe D, bleu tireté), centrée sur le VOR.
    t.cercle(vor, CTR_RAYON_M / m, 3.0, BLEU_OACI, 0.8, true);
    // Zones interdites (P, rouge hachuré) et dangereuses (D, brun hachuré léger).
    for (_, lat, lon, r, interdite) in ZONES {
        let (zn, ze) = geo_to_local(lat, lon);
        let k = v.vers_px([zn, ze]);
        let rk = r / m;
        let col = if interdite { ROUGE } else { [0.62, 0.25, 0.08] };
        let (x0, x1) = ((k.x - rk) as i32, (k.x + rk) as i32);
        let (y0, y1) = ((k.y - rk) as i32, (k.y + rk) as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                if Vec2::new(x as f32, y as f32).distance(k) < rk && (x + y).rem_euclid(14) < 2 {
                    t.melanger(x, y, col, if interdite { 0.55 } else { 0.35 });
                }
            }
        }
        t.cercle(k, rk, 2.5, col, 0.95, false);
    }
    // Frontière Congo – R. D. Congo (tireté violet), d'après Natural Earth.
    for p in &crate::atlas::geo().pays {
        if p.iso.as_deref() != Some("CD") {
            continue;
        }
        for r in &p.anneaux {
            for w in r.windows(2) {
                let (a, b) = (geo_to_local(w[0][1], w[0][0]), geo_to_local(w[1][1], w[1][0]));
                t.trait_(v.vers_px([a.0, a.1]), v.vers_px([b.0, b.1]), 2.4, [0.42, 0.10, 0.55], 0.9, Some((10.0, 6.0)));
            }
        }
    }

    // Piste de Maya-Maya à l'échelle (et symbole d'aérodrome sur la carte de navigation).
    let cap = rwy_hdg_deg().to_radians();
    let axe = [cap.cos(), cap.sin()];
    let demi = rwy_len() / 2.0;
    let bout = |s: f32| [rwy_center_n() + axe[0] * s, rwy_center_e() + axe[1] * s];
    if !detail {
        t.cercle(c, 14.0, 2.5, MAGENTA, 1.0, false);
    }
    t.trait_(v.vers_px(bout(-demi)), v.vers_px(bout(demi)), (rwy_width() / m).max(if detail { 7.0 } else { 4.0 }), if detail { NOIR } else { MAGENTA }, 1.0, None);
    // Aérodrome de Ndolo (RDC) : gris, hors d'usage pour nous.
    let (nn, ne) = geo_to_local(-4.32673, 15.32767);
    t.cercle(v.vers_px([nn, ne]), 10.0, 2.0, [0.35, 0.35, 0.38], 1.0, false);

    if !detail {
        // VOR-DME « BZ » : rose graduée.
        let c = vor;
        let r = 2600.0 / m;
        t.cercle(c, r, 1.4, BLEU_OACI, 0.9, false);
        for deg in (0..360).step_by(10) {
            let a = (deg as f32).to_radians();
            let l = if deg % 30 == 0 { 9.0 } else { 5.0 };
            let d = Vec2::new(a.sin(), -a.cos());
            t.trait_(c + d * r, c + d * (r - l), 1.2, BLEU_OACI, 0.9, None);
        }
        t.triangle(c + Vec2::new(0.0, -r - 8.0), 6.0, BLEU_OACI, true);
        // NDB en finale 05 (cercle pointillé magenta).
        let ndb = crate::aerodrome::final_approach_state(5500.0, 0.0, 0.0).position;
        let pn = v.vers_px([ndb.x, ndb.y]);
        for rr in [5.0, 9.0, 13.0] {
            t.cercle(pn, rr, 1.2, MAGENTA, 0.9, true);
        }
        t.disque(pn, 2.5, MAGENTA, 1.0);
    }
    // Autres balises et aérodromes de la base OurAirports (côté RDC compris).
    if !detail {
        for b in autres_balises() {
            let c = v.vers_px(b.1);
            if b.2.starts_with("VOR") {
                t.cercle(c, 1800.0 / m, 1.4, BLEU_OACI, 0.9, false);
                t.disque(c, 2.5, BLEU_OACI, 1.0);
                if b.2.contains("DME") {
                    t.cercle(c, 6.0, 1.2, BLEU_OACI, 1.0, false);
                }
            } else {
                for rr in [4.0, 8.0, 12.0] {
                    t.cercle(c, rr, 1.0, MAGENTA, 0.9, true);
                }
                t.disque(c, 2.5, MAGENTA, 1.0);
            }
        }
        for a in autres_aerodromes() {
            let c = v.vers_px(a.1);
            t.cercle(c, 9.0, 2.2, [0.40, 0.40, 0.45], 1.0, false);
            t.disque(c, 3.0, [0.40, 0.40, 0.45], 1.0);
        }
    }
    // Points de report VFR (triangles bleus pleins).
    for (code, _, lat, lon) in POINTS {
        let (n, e) = geo_to_local(lat, lon);
        let p = v.vers_px([n, e]);
        if p.x > 0.0 && p.y > 0.0 && p.x < v.w as f32 && p.y < v.h as f32 {
            t.triangle(p, if detail { 10.0 } else { 8.0 }, BLEU_OACI, true);
        }
        let _ = code;
    }
    // Barre d'échelle : 0 – 5 – 10 NM (en bas à gauche).
    if !detail {
        let y = v.h as f32 - 26.0;
        let x0 = 30.0;
        let nm = 1852.0 / m;
        for i in 0..10 {
            let col = if i % 2 == 0 { NOIR } else { [1.0; 3] };
            t.trait_(Vec2::new(x0 + i as f32 * nm, y), Vec2::new(x0 + (i + 1) as f32 * nm, y), 6.0, col, 1.0, None);
        }
        t.trait_(Vec2::new(x0, y - 4.0), Vec2::new(x0 + 10.0 * nm, y - 4.0), 1.0, NOIR, 1.0, None);
        t.trait_(Vec2::new(x0, y + 4.0), Vec2::new(x0 + 10.0 * nm, y + 4.0), 1.0, NOIR, 1.0, None);
    }
}

/// Tour de piste 05 main gauche (côté nord-ouest), 1 000 ft au-dessus du
/// terrain : coins (nord, est) dans l'ordre montée initiale, vent traversier,
/// vent arrière, étape de base, finale.
pub(crate) fn tour_de_piste() -> [[f32; 2]; 4] {
    let cap = rwy_hdg_deg().to_radians();
    let (ax, perp) = ([cap.cos(), cap.sin()], [(cap - std::f32::consts::FRAC_PI_2).cos(), (cap - std::f32::consts::FRAC_PI_2).sin()]);
    let p = |s: f32, d: f32| [rwy_center_n() + ax[0] * s + perp[0] * d, rwy_center_e() + ax[1] * s + perp[1] * d];
    let (debut, fin) = (-rwy_len() / 2.0 - 1500.0, rwy_len() / 2.0 + 1500.0);
    [p(fin, 0.0), p(fin, 1800.0), p(debut, 1800.0), p(debut, 0.0)]
}

/// Dessine la VAC : tour de piste et flèches de départ / d'arrivée.
fn procedures(t: &mut Toile, v: &Vue) {
    let c = tour_de_piste();
    // Vent traversier, vent arrière, étape de base (tiretés), puis finale
    // jusqu'au seuil 05 et montée initiale depuis l'extrémité 23 (trait plein).
    for k in 0..3 {
        t.trait_(v.vers_px(c[k]), v.vers_px(c[k + 1]), 3.0, MAGENTA, 0.95, Some((14.0, 8.0)));
    }
    let cap = rwy_hdg_deg().to_radians();
    let seuil = |s: f32| [rwy_center_n() + cap.cos() * s, rwy_center_e() + cap.sin() * s];
    t.trait_(v.vers_px(c[3]), v.vers_px(seuil(-rwy_len() / 2.0)), 3.0, MAGENTA, 0.95, None);
    t.trait_(v.vers_px(seuil(rwy_len() / 2.0)), v.vers_px(c[0]), 3.0, MAGENTA, 0.95, None);
    // Voies de circulation et aires (aerodrome.json, OSM).
    let g = crate::aerodrome::geometrie();
    for aire in &g.aires {
        // Aires de trafic : contour gris.
        for w in aire.contour.windows(2) {
            t.trait_(v.vers_px([w[0][1], w[0][0]]), v.vers_px([w[1][1], w[1][0]]), 1.5, [0.35, 0.35, 0.38], 1.0, None);
        }
    }
    for voie in &g.voies {
        for w in voie.axe.windows(2) {
            t.trait_(v.vers_px([w[0][1], w[0][0]]), v.vers_px([w[1][1], w[1][0]]), (voie.largeur / v.m_par_px()).max(1.5), [0.35, 0.35, 0.38], 1.0, None);
        }
    }
}

/// Image d'une carte avec la route du plan de vol (magenta) par-dessus le fond.
pub(crate) fn avec_route(base: &[u8], v: &Vue, route: &[[f32; 2]]) -> Vec<u8> {
    let mut img = base.to_vec();
    if route.len() < 2 {
        return img;
    }
    let mut t = Toile { w: v.w as usize, h: v.h as usize, px: Vec::new() };
    t.px = img.chunks(4).map(|p| [0, 1, 2].map(|k| (p[k] as f32 / 255.0).powf(2.2))).collect();
    for w in route.windows(2) {
        t.trait_(v.vers_px(w[0]), v.vers_px(w[1]), 4.0, MAGENTA, 0.9, None);
    }
    for p in &route[1..route.len() - 1] {
        let q = v.vers_px(*p);
        t.cercle(q, 9.0, 3.0, MAGENTA, 1.0, false);
    }
    img = t.octets();
    img
}

/// Fond complet (sans route) d'une carte, en sRGB 8 bits.
pub(crate) fn fond_carte(v: &Vue, vac: bool) -> Vec<u8> {
    let mut t = fond(v, vac);
    aeronautique(&mut t, v, vac);
    if vac {
        procedures(&mut t, v);
    }
    t.octets()
}

pub(crate) fn image(v: &Vue, octets: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: v.w, height: v.h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        octets,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}

/// Cartes dessinées en arrière-plan (fond nav, nav, VAC, ILS).
static CARTES_PRETES: std::sync::Mutex<Option<(Vec<u8>, Image, Image, Image)>> = std::sync::Mutex::new(None);

/// Pose les cartes dès qu'elles sont dessinées.
pub(crate) fn finir_cartes(mut cartes: ResMut<Cartes>, mut images: ResMut<Assets<Image>>) {
    if cartes.fond_nav.is_empty() && cartes.nav != Handle::default() {
        cartes.preparer(&mut images);
    }
}

/// Images des deux cartes et fonds en cache (calculés à la première ouverture).
#[derive(Resource, Default)]
pub(crate) struct Cartes {
    pub(crate) nav: Handle<Image>,
    pub(crate) vac: Handle<Image>,
    fond_nav: Vec<u8>,
    route: Option<Vec<[f32; 2]>>,
    /// Atlas : carte des aérodromes du pays affiché (et son emprise).
    pub(crate) atlas: Handle<Image>,
    pub(crate) atlas_emprise: Option<crate::atlas::Emprise>,
    atlas_cle: Option<Option<String>>,
    /// Carte ILS Z RWY 05 de Maya-Maya.
    pub(crate) ils: Handle<Image>,
    /// VAC générée de l'aérodrome choisi dans l'atlas.
    pub(crate) vac_ad: Handle<Image>,
    vac_ad_cle: Option<String>,
}

impl Cartes {
    /// Construit les images de base (nav, VAC, carte ILS) si ce n'est pas déjà
    /// fait, sans toucher à la route déposée. Appelable par n'importe quel
    /// afficheur qui a seulement besoin d'une image prête (carte d'approche,
    /// rejeu…).
    pub(crate) fn preparer(&mut self, images: &mut Assets<Image>) {
        if !self.fond_nav.is_empty() {
            return;
        }
        // Premier appel : images provisoires tout de suite (les poignées servent
        // déjà à l'interface), dessin des cartes dans un fil à part.
        if self.nav == Handle::default() {
            let vide = || Image::new(Extent3d::default(), TextureDimension::D2, vec![0, 0, 0, 0], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD);
            self.nav = images.add(vide());
            self.vac = images.add(vide());
            self.ils = images.add(vide());
            let region = crate::region::r();
            std::thread::spawn(move || {
                let c = crate::region::avec_region(region, || {
                    let fond = fond_carte(&NAV, false);
                    let nav = image(&NAV, fond.clone());
                    let vac = { let v = vac(); image(&v, fond_carte(&v, true)) };
                    let v = Vue { e0: 0.0, e1: 1.0, n0: 0.0, n1: 1.0, w: crate::ils::W, h: crate::ils::H };
                    (fond, nav, vac, image(&v, crate::ils::carte_ils()))
                });
                *CARTES_PRETES.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
            });
        }
        // Dessin fini : les vraies images remplacent les provisoires.
        if let Some((fond, nav, vac, ils)) = CARTES_PRETES.lock().unwrap_or_else(|e| e.into_inner()).take() {
            self.fond_nav = fond;
            let _ = images.insert(&self.nav, nav);
            let _ = images.insert(&self.vac, vac);
            let _ = images.insert(&self.ils, ils);
        }
    }

    /// Prépare les images si besoin et redessine la route si elle a changé.
    pub(crate) fn mettre_a_jour(&mut self, images: &mut Assets<Image>, route: &[[f32; 2]]) {
        self.preparer(images);
        if self.fond_nav.is_empty() {
            return; // cartes encore en dessin
        }
        if self.route.as_deref() != Some(route) {
            if let Some(img) = images.get_mut(&self.nav) {
                img.data = avec_route(&self.fond_nav, &NAV, route);
            }
            self.route = Some(route.to_vec());
        }
    }

    /// Carte des aérodromes d'un pays (`None` : toute l'Afrique centrale).
    pub(crate) fn atlas(&mut self, images: &mut Assets<Image>, iso: Option<&str>) {
        let cle = iso.map(str::to_string);
        if self.atlas_cle.as_ref() == Some(&cle) {
            return;
        }
        let (e, octets) = crate::atlas::carte_aerodromes(iso);
        let img = Image::new(
            Extent3d { width: e.w, height: e.h, depth_or_array_layers: 1 },
            TextureDimension::D2,
            octets,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
        );
        self.atlas = images.add(img);
        self.atlas_emprise = Some(e);
        self.atlas_cle = Some(cle);
    }

    /// VAC générée d'un aérodrome de l'atlas.
    pub(crate) fn vac_aerodrome(&mut self, images: &mut Assets<Image>, ident: &str) {
        if self.vac_ad_cle.as_deref() == Some(ident) {
            return;
        }
        let Some(a) = crate::atlas::aerodrome(ident) else { return };
        let n = crate::atlas::VAC_PX;
        let img = Image::new(
            Extent3d { width: n, height: n, depth_or_array_layers: 1 },
            TextureDimension::D2,
            crate::atlas::vac_generee(a),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
        );
        self.vac_ad = images.add(img);
        self.vac_ad_cle = Some(ident.to_string());
    }
}

/// Style d'une étiquette de carte.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Style {
    Lieu,
    Point,
    Espace,
    Interdit,
    Aerodrome,
    Balise,
    Echelle,
    /// Carte d'approche aux instruments (texte noir) : titre, normal, gras, petit, alerte.
    PlaqueTitre,
    Plaque,
    PlaqueGras,
    PlaquePetit,
    PlaqueAlerte,
}

pub(crate) struct Etiquette {
    pub(crate) pos: Vec2,
    pub(crate) texte: String,
    pub(crate) style: Style,
}

/// Textes de la carte de navigation (positions en fraction de l'image).
pub(crate) fn etiquettes_nav() -> Vec<Etiquette> {
    let v = NAV;
    let mut e = Vec::new();
    let mut ajouter = |p: [f32; 2], d: Vec2, texte: &str, style: Style| {
        e.push(Etiquette { pos: v.vers_frac(p) + d, texte: texte.to_string(), style });
    };
    ajouter([0.0, 0.0], Vec2::new(-0.165, 0.02), "BRAZZAVILLE Maya-Maya FCBB\n321 m (1053 ft) · RWY 05/23 3300 m\nTWR 118.7 – 121.1 · APP 127.1", Style::Aerodrome);
    ajouter(crate::instruments::VOR_NE, Vec2::new(0.012, -0.05), "VOR-DME BZ 113.1\nCH 78X", Style::Balise);
    let ndb = crate::aerodrome::final_approach_state(5500.0, 0.0, 0.0).position;
    ajouter([ndb.x, ndb.y], Vec2::new(-0.075, 0.012), "NDB 345", Style::Balise);
    let vor = crate::instruments::VOR_NE;
    ajouter(
        [vor[0] + CTR_RAYON_M * 0.62, vor[1] - CTR_RAYON_M * 0.62],
        Vec2::ZERO,
        "CTR BRAZZAVILLE · classe D\nSFC – 900 m sol (≈ 4000 ft)\nTWR 118.7 · APP 127.1",
        Style::Espace,
    );
    // Balises et aérodromes voisins, avec leurs fréquences (comme sur un GPS).
    for (ident, p, genre, freq) in autres_balises() {
        ajouter(p, Vec2::new(0.008, 0.006), &format!("{genre} {ident}\n{freq}"), Style::Balise);
    }
    for (texte, p) in autres_aerodromes() {
        ajouter(p, Vec2::new(0.009, -0.008), &texte, Style::Aerodrome);
    }
    ajouter([-2500.0, 31000.0], Vec2::ZERO, "FIR BRAZZAVILLE ↑\nFIR KINSHASA ↓", Style::Espace);
    for (nom, lat, lon, r, interdite) in ZONES {
        let (zn, ze) = geo_to_local(lat, lon);
        ajouter([zn + r * 0.3, ze - r * 0.4], Vec2::ZERO, nom, if interdite { Style::Interdit } else { Style::Espace });
    }
    for (code, nom, lat, lon) in POINTS {
        let (n, ee) = geo_to_local(lat, lon);
        ajouter([n, ee], Vec2::new(0.012, -0.012), &format!("{code}\n{nom}"), Style::Point);
    }
    for (nom, lat, lon) in [
        ("BRAZZAVILLE", -4.268, 15.283),
        ("Talangaï", -4.222, 15.294),
        ("Bacongo", -4.293, 15.258),
        ("KINSHASA", -4.335, 15.32),
        ("R. D. CONGO", -4.40, 15.42),
        ("CONGO", -4.10, 15.40),
        ("Pool Malebo", -4.17, 15.44),
        ("Fleuve Congo", -4.30, 15.20),
    ] {
        let (n, ee) = geo_to_local(lat, lon);
        ajouter([n, ee], Vec2::ZERO, nom, Style::Lieu);
    }
    e.push(Etiquette { pos: Vec2::new(30.0 / v.w as f32, 1.0 - 52.0 / v.h as f32), texte: "0        2        4        6        8       10 NM".into(), style: Style::Echelle });
    e
}

/// Balises de la base OurAirports dans la carte de navigation, hors VOR BZ
/// (dessiné à part) : (indicatif, position, type, fréquence lisible).
pub(crate) fn autres_balises() -> Vec<(String, [f32; 2], String, String)> {
    crate::atlas::donnees()
        .balises
        .iter()
        .filter(|b| b.ident != "BZ")
        .filter_map(|b| {
            let (n, e) = geo_to_local(b.lat, b.lon);
            let dans = n > NAV.n0 && n < NAV.n1 && e > NAV.e0 && e < NAV.e1;
            let f = b.frequence_khz.map(|k| if k > 2000.0 { format!("{:.2}", k / 1000.0) } else { format!("{k:.0} kHz") }).unwrap_or_default();
            dans.then(|| (b.ident.clone(), [n, e], b.genre.clone(), f))
        })
        .collect()
}

/// Aérodromes de la carte de navigation hors Maya-Maya : (cartouche, position).
pub(crate) fn autres_aerodromes() -> Vec<(String, [f32; 2])> {
    crate::atlas::donnees()
        .aerodromes
        .iter()
        .filter(|a| a.ident != "FCBB")
        .filter_map(|a| {
            let (n, e) = geo_to_local(a.lat, a.lon);
            let dans = n > NAV.n0 && n < NAV.n1 && e > NAV.e0 && e < NAV.e1;
            let mut t = format!("{} {}", a.ident, a.ville.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| a.nom.clone()));
            let fr: Vec<String> = a
                .frequences
                .iter()
                .filter(|f| ["TWR", "APP", "GND"].contains(&f.genre.as_str()))
                .filter_map(|f| f.mhz.map(|m| format!("{} {m:.1}", f.genre)))
                .collect();
            if !fr.is_empty() {
                t += &format!("\n{}", fr.join(" · "));
            }
            dans.then_some((t, [n, e]))
        })
        .collect()
}

/// Textes de la carte VAC.
pub(crate) fn etiquettes_vac() -> Vec<Etiquette> {
    let v = vac();
    let c = tour_de_piste();
    let mut e = Vec::new();
    let mut ajouter = |p: [f32; 2], d: Vec2, texte: &str, style: Style| {
        e.push(Etiquette { pos: v.vers_frac(p) + d, texte: texte.to_string(), style });
    };
    let mil = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    ajouter(mil(c[1], c[2]), Vec2::new(-0.06, -0.03), "VENT ARRIÈRE 05\n2050 ft QNH", Style::Point);
    ajouter(c[2], Vec2::new(-0.05, 0.01), "ÉTAPE DE BASE", Style::Point);
    ajouter(c[3], Vec2::new(0.0, 0.02), "FINALE 05", Style::Point);
    ajouter(c[1], Vec2::new(0.01, -0.03), "VENT TRAVERSIER", Style::Point);
    let cap = rwy_hdg_deg().to_radians();
    ajouter([rwy_center_n() + cap.cos() * 1800.0, rwy_center_e() + cap.sin() * 1800.0], Vec2::new(0.02, 0.0), "23", Style::Aerodrome);
    ajouter([rwy_center_n() - cap.cos() * 1800.0, rwy_center_e() - cap.sin() * 1800.0], Vec2::new(-0.04, 0.0), "05", Style::Aerodrome);
    ajouter([rwy_center_n(), rwy_center_e()], Vec2::new(0.03, 0.02), "FCBB  1047 ft\n3300 × 45 m", Style::Aerodrome);
    for (code, nom, lat, lon) in POINTS {
        let (n, ee) = geo_to_local(lat, lon);
        let f = v.vers_frac([n, ee]);
        if f.x > 0.0 && f.x < 1.0 && f.y > 0.0 && f.y < 1.0 {
            ajouter([n, ee], Vec2::new(0.015, -0.015), &format!("{code} {nom}"), Style::Point);
        }
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_aller_retour() {
        for p in [[0.0, 0.0], [5000.0, -3000.0], [-12000.0, 20000.0]] {
            let q = NAV.depuis_frac(NAV.vers_frac(p));
            assert!((q[0] - p[0]).abs() < 0.01 && (q[1] - p[1]).abs() < 0.01);
        }
        // Le nord est en haut, l'est à droite.
        assert!(NAV.vers_frac([1000.0, 0.0]).y < NAV.vers_frac([0.0, 0.0]).y);
        assert!(NAV.vers_frac([0.0, 1000.0]).x > NAV.vers_frac([0.0, 0.0]).x);
    }

    #[test]
    fn fond_dessine_eau_et_terre() {
        let v = Vue { w: 240, h: 180, ..NAV };
        let img = fond_carte(&v, false);
        assert_eq!(img.len(), 240 * 180 * 4);
        // Le fleuve et le Pool Malebo apparaissent en bleu (une part notable de la carte).
        let bleus = img.chunks(4).filter(|p| p[2] as i32 > p[0] as i32 + 40).count();
        assert!(bleus > 240 * 180 / 20, "{bleus} pixels d'eau");
        // Et la terre en vert / ocre.
        let terre = img.chunks(4).filter(|p| p[1] > p[2]).count();
        assert!(terre > 240 * 180 / 3, "{terre}");
    }

    #[test]
    fn tour_de_piste_a_gauche_de_la_piste_05() {
        // Main gauche en 05 : vent arrière au nord-ouest de la piste.
        let c = tour_de_piste();
        let cap = rwy_hdg_deg().to_radians();
        let gauche = [cap.sin(), -cap.cos()]; // 90° à gauche de l'axe 050° : nord-ouest
        let mil = [(c[1][0] + c[2][0]) / 2.0 - rwy_center_n(), (c[1][1] + c[2][1]) / 2.0 - rwy_center_e()];
        assert!(mil[0] * gauche[0] + mil[1] * gauche[1] > 1500.0);
    }
}
