//! Murs de clôture des parcelles, comme dans les quartiers de Brazzaville :
//! un mur en parpaings crépi (2,2 à 2,6 m) entre des poteaux tous les ~3 m,
//! et un portail en tôle peinte du côté de la rue.
//!
//! OSM ne connaît pas les limites de parcelles : elles sont déduites autour de
//! chaque maison modélisée (`maisons.rs`, hors immeubles). Sur chaque côté, le
//! mur est posé à ~3 m de la façade, ramené à mi-chemin du voisin le plus
//! proche et arrêté à la limite de l'emprise de la rue (`trafic::Voie::emprise` :
//! ~10 m de mur à mur dans une ruelle, bien plus le long des avenues). Une
//! façade collée à la rue ou au voisin n'a pas de mur de ce côté. Le portail
//! est sur le côté qui regarde la rue la plus proche. Enfin, tout bout de mur
//! qui tomberait dans l'emprise d'une rue (maison d'angle, rue en biais) est
//! coupé : la chaussée et ses abords restent toujours libres.
//!
//! L'intérieur de chaque parcelle reçoit un sol de cour (sable balayé, terre
//! rouge, terre grise ou dalle de ciment) qui remplace la photo satellite,
//! floue vue du sol.
//!
//! Tout est fusionné par cellule de 250 m (maillages « crépi », « portails » et
//! « cours » par cellule), couleurs par maison en couleurs de sommet, textures
//! procédurales : rien à licencier.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::render::mesh::{Indices, MeshAabb, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::view::VisibilityRange;

use crate::camera::ChaseCam;
use crate::decor::{fbm, hash, make_image};
use crate::maisons::{Empreinte, MaisonsVille, MAILLE};
use crate::trafic::Reseau;
use crate::world::terrain_mesh_height;

/// Rayon (m) : cellules dont le centre est plus proche reçoivent leurs murs.
const RAYON: f32 = 380.0;
/// Au-dessus de cette hauteur sol (m), pas de murs (invisibles d'en haut).
const PLAFOND: f32 = 300.0;
/// Distance (m) de la façade au mur, sans voisin ni rue.
const RECUL: f32 = 3.0;
/// Côté rue : en dessous de ce recul (m), pas de mur (façade sur la rue).
const RECUL_MIN: f32 = 0.7;
/// Côté voisin : recul minimal (m) ; en dessous d'un écart de `MITOYEN` m entre
/// façades, les maisons sont mitoyennes et il n'y a pas de mur.
const RECUL_VOISIN: f32 = 0.35;
const MITOYEN: f32 = 0.6;
/// Écart (m) gardé de part et d'autre de la mi-distance au voisin (deux murs
/// voisins ne se confondent pas).
const JEU_VOISIN: f32 = 0.12;
/// Pas (m) de la découpe des murs hors des emprises de rues.
const PAS_DECOUPE: f32 = 0.25;
/// Distance (m) jusqu'où une route compte pour une maison.
const PORTEE_ROUTE: f32 = 35.0;
const EPAIS: f32 = 0.2;
const POTEAU: f32 = 0.32;
const LARGEUR_PORTAIL: f32 = 3.0;
/// Hauteur (m) d'une maille de texture (u le long du mur, v en hauteur).
const TUILE: f32 = 2.5;
/// Taille (m) d'une maille de texture du sol de cour.
const TUILE_COUR: f32 = 6.0;
/// Hauteur (m) du sol de cour au-dessus du sol photo (pas de scintillement).
const COUR_DESSUS: f32 = 0.12;
/// Pas (m) de la grille du sol de cour (suit le relief).
const PAS_COUR: f32 = 2.0;

/// Un élément de clôture : boîte de `a` à `b` (est, nord), au sol.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Piece {
    pub(crate) a: Vec2,
    pub(crate) b: Vec2,
    pub(crate) epais: f32,
    pub(crate) haut: f32,
    pub(crate) portail: bool,
}

/// Côtés d'une emprise : (normale sortante, demi-taille dans l'axe, demi-taille en travers).
fn cotes(e: &Empreinte) -> [(Vec2, f32, f32); 4] {
    [(e.u, e.l, e.w_), (-e.u, e.l, e.w_), (e.w, e.w_, e.l), (-e.w, e.w_, e.l)]
}

/// Demi-taille d'une emprise projetée sur l'axe `n`.
fn demi_sur(e: &Empreinte, n: Vec2) -> f32 {
    e.l * e.u.dot(n).abs() + e.w_ * e.w.dot(n).abs()
}

/// Clôture d'une maison : murs (en panneaux entre poteaux) et portail.
/// `route` : point d'axe de la rue la plus proche et demi-emprise (m) de cette rue.
/// Clôture d'une maison et coins de sa cour (antihoraire, est/nord).
pub(crate) fn cloture(e: &Empreinte, voisins: &[Empreinte], route: Option<(Vec2, f32)>, graine: u32) -> (Vec<Piece>, [Vec2; 4]) {
    let g = |k: u32| hash(graine as i32, k as i32, 7_301);
    let recul0 = RECUL * (0.75 + 0.5 * g(1));
    let cs = cotes(e);
    let mut recul = [recul0; 4];
    let mut bloque = [false; 4];
    // Chaque voisin compte pour UN côté : celui vers lequel il est le plus
    // nettement (écart rapporté aux tailles), pas les côtés qu'il frôle en diagonale.
    for v in voisins {
        let d = v.c - e.c;
        let sep = |k: usize| {
            let (n, dn, _) = cs[k];
            d.dot(n) / (dn + demi_sur(v, n)).max(0.1)
        };
        let k = (0..4).max_by(|&a, &b| sep(a).total_cmp(&sep(b))).unwrap();
        let (n, dn, dt) = cs[k];
        let lat = Vec2::new(-n.y, n.x);
        let decal = d.dot(lat).abs();
        let demi_lat = demi_sur(v, lat);
        if d.dot(n) <= 0.0 || decal > dt + recul0 + demi_lat {
            continue;
        }
        let ecart = d.dot(n) - dn - demi_sur(v, n);
        // Mitoyen : façades collées et bien en face l'une de l'autre.
        if ecart < MITOYEN && decal < dt + demi_lat - 1.0 {
            bloque[k] = true;
        }
        // Entre deux maisons proches, le mur passe quand même au milieu.
        recul[k] = recul[k].min((ecart / 2.0 - JEU_VOISIN).max(RECUL_VOISIN));
    }
    for (k, &(n, dn, dt)) in cs.iter().enumerate() {
        let lat = Vec2::new(-n.y, n.x);
        if let Some((p, demi_emprise)) = route {
            let d = p - e.c;
            let proj = d.dot(n);
            if proj > 0.0 && d.dot(lat).abs() < dt + recul0 + 4.0 {
                let r = proj - dn - demi_emprise;
                bloque[k] |= r < RECUL_MIN;
                recul[k] = recul[k].min(r);
            }
        }
    }
    let present: [bool; 4] = std::array::from_fn(|k| !bloque[k]);
    let r: [f32; 4] = std::array::from_fn(|k| if present[k] { recul[k] } else { 0.0 });
    // Côté de la rue : celui qui la regarde le mieux.
    let cote_rue = route.and_then(|(p, _)| {
        let d = (p - e.c).normalize_or_zero();
        (0..4).filter(|&k| present[k]).max_by(|&a, &b| cs[a].0.dot(d).total_cmp(&cs[b].0.dot(d)))
    });

    // Coins de la parcelle (u : +u / −u = côtés 0 / 1 ; w : +w / −w = 2 / 3).
    let (u0, u1) = (-(e.l + r[1]), e.l + r[0]);
    let (w0, w1) = (-(e.w_ + r[3]), e.w_ + r[2]);
    let pt = |a: f32, b: f32| e.c + e.u * a + e.w * b;
    let segments = [
        (pt(u1, w0), pt(u1, w1)), // côté +u
        (pt(u0, w1), pt(u0, w0)), // côté −u
        (pt(u1, w1), pt(u0, w1)), // côté +w
        (pt(u0, w0), pt(u1, w0)), // côté −w
    ];
    let haut = 2.2 + 0.4 * g(2);
    let mut out = Vec::new();
    for k in 0..4 {
        if !present[k] {
            continue;
        }
        let (a, b) = segments[k];
        let long = a.distance(b);
        if long < 1.0 {
            continue;
        }
        if cote_rue == Some(k) && long > LARGEUR_PORTAIL + 2.0 * POTEAU + 1.0 {
            // Portail un peu décalé du milieu.
            let jeu = (long - LARGEUR_PORTAIL) / 2.0 - POTEAU - 0.5;
            let m = long / 2.0 + jeu * (g(3) - 0.5);
            let dir = (b - a) / long;
            let pa = a + dir * (m - LARGEUR_PORTAIL / 2.0);
            let pb = a + dir * (m + LARGEUR_PORTAIL / 2.0);
            panneaux(&mut out, a, pa, haut);
            panneaux(&mut out, pb, b, haut);
            out.push(Piece { a: pa, b: pb, epais: 0.08, haut: haut - 0.2, portail: true });
        } else {
            panneaux(&mut out, a, b, haut);
        }
    }
    // Cour : jusqu'au pied intérieur des murs (au ras de la façade sans mur).
    let dedans = |r: f32, p: bool| if p { r - EPAIS / 2.0 } else { r.min(0.3) };
    let (c0, c1) = (-(e.l + dedans(r[1], present[1])), e.l + dedans(r[0], present[0]));
    let (d0, d1) = (-(e.w_ + dedans(r[3], present[3])), e.w_ + dedans(r[2], present[2]));
    (out, [pt(c0, d0), pt(c1, d0), pt(c1, d1), pt(c0, d1)])
}

/// Mur de `a` à `b` : panneaux de ~3 m et poteaux aux extrémités et aux joints.
fn panneaux(out: &mut Vec<Piece>, a: Vec2, b: Vec2, haut: f32) {
    let long = a.distance(b);
    if long < 0.05 {
        return;
    }
    let n = (long / 3.0).ceil().max(1.0) as usize;
    let dir = (b - a) / long;
    out.push(Piece { a, b, epais: EPAIS, haut, portail: false });
    for i in 0..=n {
        let p = a + dir * (long * i as f32 / n as f32);
        out.push(Piece { a: p - dir * POTEAU / 2.0, b: p + dir * POTEAU / 2.0, epais: POTEAU, haut: haut + 0.15, portail: false });
    }
}

/// Maillage en cours (positions Bevy, normales, UV en mètres / TUILE, couleurs).
#[derive(Default)]
struct Bati {
    /// Origine du maillage (Bevy) : le centre de la cellule. Le fondu de
    /// `VisibilityRange` se mesure depuis l'origine de l'entité.
    origine: Vec3,
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Bati {
    fn quad(&mut self, p: [Vec3; 4], n: Vec3, uv: [[f32; 2]; 4], c: [f32; 4]) {
        let i0 = self.pos.len() as u32;
        for k in 0..4 {
            self.pos.push(p[k].into());
            self.nor.push(n.into());
            self.uv.push(uv[k]);
            self.col.push(c);
        }
        self.idx.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0, i0 + 2, i0 + 3]);
    }

    /// Boîte d'une pièce, du sol `y0` (enterrée) à `y1`.
    fn piece(&mut self, p: &Piece, y0: f32, y1: f32, c: [f32; 4]) {
        let d = p.b - p.a;
        let long = d.length().max(1e-3);
        let dir = d / long;
        let lat = Vec2::new(-dir.y, dir.x) * p.epais / 2.0;
        // (est, nord) → Bevy (x, y, z = −nord).
        let o = self.origine;
        let v = |q: Vec2, y: f32| Vec3::new(q.x, y, -q.y) - o;
        let c4 = [p.a - lat, p.b - lat, p.b + lat, p.a + lat];
        let (t0, t1) = (0.0, (y1 - y0) / TUILE);
        let el = long / TUILE;
        let ep = p.epais / TUILE;
        // Faces latérales (longues puis bouts), sens antihoraire vu de l'extérieur.
        let faces = [(0usize, 1usize, el), (1, 2, ep), (2, 3, el), (3, 0, ep)];
        for (i, j, l) in faces {
            let (a, b) = (c4[i], c4[j]);
            let e = b - a;
            // Normale sortante (contour antihoraire en est/nord) : (e.nord, −e.est) → Bevy (x, 0, z = −nord).
            let n = Vec3::new(e.y, 0.0, e.x).normalize_or_zero();
            self.quad([v(a, y0), v(b, y0), v(b, y1), v(a, y1)], n, [[0.0, t0], [l, t0], [l, t1], [0.0, t1]], c);
        }
        // Dessus.
        self.quad([v(c4[0], y1), v(c4[1], y1), v(c4[2], y1), v(c4[3], y1)], Vec3::Y, [[0.0, t1], [el, t1], [el, t1 + ep], [0.0, t1 + ep]], c);
    }

    /// Sol de cour sur le quadrilatère `q` (antihoraire), qui suit le relief
    /// (`sol`) par une grille de `PAS_COUR` m ; UV en coordonnées du monde.
    fn cour(&mut self, q: [Vec2; 4], dessus: f32, sol: impl Fn(Vec2) -> f32, c: [f32; 4]) {
        let (lu, lw) = (q[0].distance(q[1]), q[0].distance(q[3]));
        if lu < 0.5 || lw < 0.5 {
            return;
        }
        let (nu, nw) = ((lu / PAS_COUR).ceil().max(1.0) as u32, (lw / PAS_COUR).ceil().max(1.0) as u32);
        let o = self.origine;
        let i0 = self.pos.len() as u32;
        for j in 0..=nw {
            for i in 0..=nu {
                let (a, b) = (i as f32 / nu as f32, j as f32 / nw as f32);
                let p = q[0] + (q[1] - q[0]) * a + (q[3] - q[0]) * b;
                self.pos.push((Vec3::new(p.x, sol(p) + dessus, -p.y) - o).into());
                self.nor.push([0.0, 1.0, 0.0]);
                self.uv.push([p.x / TUILE_COUR, -p.y / TUILE_COUR]);
                self.col.push(c);
            }
        }
        let w = nu + 1;
        for j in 0..nw {
            for i in 0..nu {
                let k = i0 + j * w + i;
                self.idx.extend_from_slice(&[k, k + 1, k + w + 1, k, k + w + 1, k + w]);
            }
        }
    }

    fn maillage(self) -> Option<Mesh> {
        if self.idx.is_empty() {
            return None;
        }
        Some(
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
                .with_inserted_indices(Indices::U32(self.idx)),
        )
    }
}

/// Couleurs de crépi (linéaires) : ciment nu, blanc cassé, crème, ocre pâle,
/// rose saumon, vert d'eau, bleu ciel délavé.
const CREPIS: [[f32; 3]; 7] = [
    [0.55, 0.54, 0.52],
    [0.86, 0.84, 0.78],
    [0.85, 0.77, 0.60],
    [0.80, 0.64, 0.42],
    [0.84, 0.62, 0.54],
    [0.62, 0.76, 0.66],
    [0.62, 0.74, 0.84],
];
/// Portails en tôle peinte : vert, bleu, noir, rouge sang-de-bœuf, gris, jaune.
const PORTAILS: [[f32; 3]; 6] = [
    [0.10, 0.32, 0.18],
    [0.10, 0.22, 0.45],
    [0.07, 0.07, 0.08],
    [0.45, 0.10, 0.08],
    [0.45, 0.46, 0.48],
    [0.75, 0.58, 0.12],
];

fn lin(c: [f32; 3]) -> [f32; 4] {
    // Couleurs de sommet en linéaire : on part de valeurs sRGB.
    let f = |x: f32| x.powf(2.2);
    [f(c[0]), f(c[1]), f(c[2]), 1.0]
}

/// Sols de cour (sRGB) : sable balayé, terre rouge, terre grise, dalle de ciment.
const COURS: [[f32; 3]; 4] = [[0.80, 0.70, 0.55], [0.70, 0.47, 0.33], [0.62, 0.58, 0.52], [0.70, 0.69, 0.66]];

/// Sol de cour (6 m) : grain de sable, plaques plus sombres (arrosage,
/// ombre), traces de balai, cailloux. Teinté par la couleur de sommet.
fn image_cour() -> Image {
    const S: u32 = 512;
    make_image(S, |x, y| {
        let (u, v) = (x as f32 / S as f32, y as f32 / S as f32);
        let plaques = fbm(u, v, 3, 4, 831);
        let grain = hash(x as i32, y as i32, 832);
        let fin = fbm(u, v, 64, 2, 833);
        // Balai : stries fines dans une direction qui tourne lentement.
        let dir = fbm(u, v, 2, 2, 834) * std::f32::consts::PI;
        let t = u * dir.cos() + v * dir.sin();
        let balai = 0.5 + 0.5 * (t * 300.0 + 6.0 * fbm(u, v, 16, 2, 835)).sin();
        let mut g = 0.9 + 0.16 * (plaques - 0.5) + 0.08 * (grain - 0.5) + 0.06 * (fin - 0.5) - 0.035 * balai;
        // Cailloux et graviers.
        if hash(x as i32 / 3, y as i32 / 3, 836) > 0.985 {
            g *= 0.7;
        }
        // Taches humides / huile, rares.
        g *= 1.0 - 0.25 * (fbm(u, v, 5, 3, 837) - 0.68).max(0.0) * 4.0;
        [g, g * 0.99, g * 0.97]
    })
}

/// Crépi sur parpaings : grain, joints de blocs devinés, coulures, salissure
/// de latérite au pied (v = 0 au pied, tuile de 2,5 m).
fn image_crepi() -> Image {
    const S: u32 = 512;
    make_image(S, |x, y| {
        let (u, v) = (x as f32 / S as f32, y as f32 / S as f32);
        let grain = fbm(u, v, 64, 3, 811);
        let plaques = fbm(u, v, 4, 4, 812);
        // Parpaings de 50 × 25 cm : rangées tous les 1/10 de tuile, décalées.
        let rang = (v * 10.0).floor();
        let decal = if rang as i32 % 2 == 0 { 0.0 } else { 0.5 };
        let joint = (v * 10.0).fract() < 0.03 || ((u * 5.0 + decal).fract()) < 0.015;
        let mut g = 0.82 + 0.12 * (plaques - 0.5) + 0.10 * (grain - 0.5);
        if joint {
            g *= 0.93;
        }
        // Coulures verticales sous le chaperon (haut du mur = v proche de 1).
        let coulure = fbm(u * 6.0 % 1.0, 0.0, 8, 2, 813);
        g *= 1.0 - 0.18 * (coulure - 0.55).max(0.0) * 4.0 * v.powf(3.0);
        let mut c = [g, g, g];
        // Terre rouge projetée au pied (pluies) : 0 à 40 cm.
        let pied = (1.0 - v / 0.16).clamp(0.0, 1.0) * (0.6 + 0.4 * fbm(u, v, 16, 2, 814));
        let lat = [0.62, 0.38, 0.24];
        for k in 0..3 {
            c[k] = c[k] * (1.0 - 0.7 * pied) + lat[k] * 0.7 * pied;
        }
        c
    })
}

/// Tôle de portail : panneaux à nervures verticales, rouille par endroits.
fn image_portail() -> Image {
    const S: u32 = 256;
    make_image(S, |x, y| {
        let (u, v) = (x as f32 / S as f32, y as f32 / S as f32);
        let nervure = 0.5 + 0.5 * (u * 40.0 * std::f32::consts::TAU).sin();
        let cadre = (u * 2.5).fract() < 0.04 || (v * 2.0).fract() < 0.04;
        let mut g = 0.85 + 0.1 * nervure;
        if cadre {
            g = 0.7;
        }
        let rouille = (fbm(u, v, 8, 3, 821) - 0.62).max(0.0) * 3.0 + (1.0 - v / 0.12).clamp(0.0, 1.0) * 0.5;
        let r = rouille.clamp(0.0, 1.0);
        [g * (1.0 - r) + 0.55 * r, g * (1.0 - r) + 0.30 * r, g * (1.0 - r) + 0.15 * r]
    })
}

#[derive(Resource, Default)]
pub(crate) struct MursVille {
    /// Matériaux crépi et portail (créés au premier passage).
    mats: Option<(Handle<StandardMaterial>, Handle<StandardMaterial>, Handle<StandardMaterial>)>,
    cellules: HashMap<(i32, i32), Vec<Entity>>,
    centre: Option<Vec2>,
    a_creer: Vec<(i32, i32)>,
    /// Cellules en calcul dans des fils à part.
    taches: HashMap<(i32, i32), bevy::tasks::Task<[Option<(Mesh, bevy::render::primitives::Aabb)>; 3]>>,
}

/// Point d'axe de la rue la plus proche (est, nord) et sa demi-emprise.
fn route_proche(reseau: &Reseau, p: Vec2) -> Option<(Vec2, f32)> {
    reseau.plus_proche(p, PORTEE_ROUTE).map(|(q, _, i, _)| (q, reseau.voies[i as usize].emprise / 2.0))
}

/// Coupe une pièce de clôture là où elle entre dans l'emprise d'une rue
/// (`troncons` : axes et demi-emprises proches). Un portail ou un poteau
/// touché disparaît ; un mur garde ses morceaux hors des emprises.
pub(crate) fn decouper(p: Piece, troncons: &[(Vec2, Vec2, f32)]) -> Vec<Piece> {
    let libre = |q: Vec2| {
        troncons.iter().all(|&(a, b, r)| {
            let ab = b - a;
            let t = ((q - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            // (Tolérance : le mur posé à la limite exacte de l'emprise reste.)
            (a + ab * t).distance(q) >= r + p.epais / 2.0 - 0.3
        })
    };
    let long = p.a.distance(p.b);
    let n = (long / PAS_DECOUPE).ceil().max(1.0) as usize;
    let pts: Vec<Vec2> = (0..=n).map(|i| p.a.lerp(p.b, i as f32 / n as f32)).collect();
    let ok: Vec<bool> = pts.iter().map(|&q| libre(q)).collect();
    if ok.iter().all(|&x| x) {
        return vec![p];
    }
    if p.portail || p.epais > EPAIS {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut debut: Option<usize> = None;
    for i in 0..=n {
        match (ok[i], debut) {
            (true, None) => debut = Some(i),
            (false, Some(d)) => {
                if i - 1 > d {
                    out.push(Piece { a: pts[d], b: pts[i - 1], ..p });
                }
                debut = None;
            }
            _ => {}
        }
    }
    if let Some(d) = debut {
        if n > d {
            out.push(Piece { a: pts[d], b: pts[n], ..p });
        }
    }
    out.retain(|q| q.a.distance(q.b) >= 0.4);
    out
}

/// Centre d'une cellule en coordonnées Bevy (au niveau du sol).
fn origine(c: (i32, i32)) -> Vec3 {
    let (e, n) = ((c.0 as f32 + 0.5) * MAILLE, (c.1 as f32 + 0.5) * MAILLE);
    Vec3::new(e, terrain_mesh_height(n, e), -n)
}

/// Parcelle de la maison `n` : emprise, pièces de clôture et sol de cour
/// (`None` pour un immeuble, une maison de l'aérodrome ou un modèle non chargé).
fn parcelle(v: &MaisonsVille, reseau: &Reseau, n: u32) -> Option<(Empreinte, Vec<Piece>, [Vec2; 4])> {
    if v.maison(n).immeuble {
        return None;
    }
    let e = v.empreinte(n)?;
    if crate::aerodrome::airfield_distance(e.c.y, e.c.x) <= 0.0 {
        return None;
    }
    let portee = e.l.max(e.w_) + 2.0 * RECUL + 25.0;
    let voisins: Vec<Empreinte> = v.autour(e.c, portee).filter(|&k| k != n).filter_map(|k| v.empreinte(k)).collect();
    let (pieces, cour) = cloture(&e, &voisins, route_proche(reseau, e.c), n.wrapping_mul(2_654_435_761));
    let troncons = reseau.troncons_pres(e.c, portee + 15.0);
    let pieces = pieces.into_iter().flat_map(|p| decouper(p, &troncons)).collect();
    Some((e, pieces, cour))
}

fn sol_mur(q: Vec2) -> f32 {
    terrain_mesh_height(q.y, q.x) + crate::hd::dessus_hd(q.y, q.x)
}

/// Pièces de clôture de la maison `n` réellement posées (pas dans le fleuve),
/// avec le bas et le haut (m) de chacune : obstacles du trajet à pied.
pub(crate) fn murs_de(v: &MaisonsVille, reseau: &Reseau, n: u32) -> Vec<(Piece, f32, f32)> {
    let Some((_, pieces, _)) = parcelle(v, reseau, n) else { return Vec::new() };
    pieces
        .into_iter()
        .filter(|p| crate::region::shore_distance((p.a.y + p.b.y) / 2.0, (p.a.x + p.b.x) / 2.0) >= 1.0)
        .map(|p| {
            let s = sol_mur((p.a + p.b) / 2.0);
            let bas = if p.portail { s } else { sol_mur(p.a).min(sol_mur(p.b)).min(s) - 0.4 };
            (p, bas, s + p.haut)
        })
        .collect()
}

/// Murs d'une cellule : (maillage crépi, maillage portails, maillage cours).
fn cellule(v: &MaisonsVille, reseau: &Reseau, c: (i32, i32)) -> [Option<Mesh>; 3] {
    let origine = origine(c);
    let (mut crepi, mut tole, mut sols) = (Bati { origine, ..default() }, Bati { origine, ..default() }, Bati { origine, ..default() });
    let sol = sol_mur;
    for &n in v.dans_cellule(c) {
        let Some((e, pieces, cour)) = parcelle(v, reseau, n) else { continue };
        let couleur = lin(CREPIS[(hash(n as i32, 3, 7_311) * CREPIS.len() as f32) as usize % CREPIS.len()]);
        let teinte = lin(PORTAILS[(hash(n as i32, 5, 7_313) * PORTAILS.len() as f32) as usize % PORTAILS.len()]);
        if crate::region::shore_distance(e.c.y, e.c.x) > 3.0 {
            let teinte_sol = lin(COURS[(hash(n as i32, 9, 7_317) * COURS.len() as f32) as usize % COURS.len()]);
            // Petit écart par maison : deux cours qui se touchent ne scintillent pas.
            sols.cour(cour, COUR_DESSUS + 0.02 * hash(n as i32, 13, 7_319), sol, teinte_sol);
        }
        for p in pieces {
            if crate::region::shore_distance((p.a.y + p.b.y) / 2.0, (p.a.x + p.b.x) / 2.0) < 1.0 {
                continue;
            }
            let mid = (p.a + p.b) / 2.0;
            let s = sol(mid);
            let bas = sol(p.a).min(sol(p.b)).min(s) - 0.4;
            if p.portail {
                tole.piece(&p, s, s + p.haut, teinte);
            } else {
                crepi.piece(&p, bas, s + p.haut, couleur);
            }
        }
    }
    [crepi.maillage(), tole.maillage(), sols.maillage()]
}

pub(crate) fn maj_murs(
    mut commands: Commands,
    mut murs: ResMut<MursVille>,
    v: Res<MaisonsVille>,
    reseau: Res<Reseau>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    cam: Query<&GlobalTransform, With<ChaseCam>>,
    generation: Res<crate::monde::Generation>,
    mut copie: Local<Option<(u32, std::sync::Arc<MaisonsVille>, std::sync::Arc<Reseau>)>>,
    mut textures: Local<Option<bevy::tasks::Task<[Image; 3]>>>,
    mut pretes: Local<Option<[Handle<Image>; 3]>>,
) {
    use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool};
    if !v.pret() {
        return;
    }
    // Textures procédurales (~0,4 s de calcul) : préparées à part, une fois.
    // (gardées d'une ville à l'autre : les murs sont remis à neuf à chaque bascule)
    if pretes.is_none() {
        let t = textures.get_or_insert_with(|| AsyncComputeTaskPool::get().spawn(async { [image_crepi(), image_portail(), image_cour()] }));
        let Some([crepi, portail, cour]) = block_on(future::poll_once(t)) else { return };
        *textures = None;
        *pretes = Some([images.add(crepi), images.add(portail), images.add(cour)]);
    }
    if murs.mats.is_none() {
        let Some([crepi, portail, cour]) = pretes.clone() else { return };
        let crepi = materials.add(StandardMaterial { base_color_texture: Some(crepi), perceptual_roughness: 0.95, ..default() });
        let tole = materials.add(StandardMaterial { base_color_texture: Some(portail), metallic: 0.55, perceptual_roughness: 0.5, ..default() });
        let cour = materials.add(StandardMaterial { base_color_texture: Some(cour), perceptual_roughness: 1.0, reflectance: 0.3, ..default() });
        murs.mats = Some((crepi, tole, cour));
    }
    // Copie des données de la ville pour les fils de calcul (une fois par ville).
    if copie.as_ref().is_none_or(|c| c.0 != generation.0) {
        *copie = Some((generation.0, std::sync::Arc::new(v.clone()), std::sync::Arc::new(reseau.clone())));
    }
    let Ok(cam) = cam.get_single() else { return };
    let p = cam.translation();
    let ici = Vec2::new(p.x, -p.z);
    let haut = p.y - terrain_mesh_height(ici.y, ici.x);

    let voulues: Vec<(i32, i32)> = if haut > PLAFOND {
        Vec::new()
    } else {
        let r = (RAYON / MAILLE).ceil() as i32 + 1;
        let k = ((ici.x / MAILLE).floor() as i32, (ici.y / MAILLE).floor() as i32);
        let mut l = Vec::new();
        for i in k.0 - r..=k.0 + r {
            for j in k.1 - r..=k.1 + r {
                let c = Vec2::new((i as f32 + 0.5) * MAILLE, (j as f32 + 0.5) * MAILLE);
                if c.distance(ici) <= RAYON {
                    l.push((i, j));
                }
            }
        }
        l
    };
    if murs.centre.is_none_or(|c| c.distance(ici) > 30.0) || voulues.is_empty() != murs.cellules.is_empty() {
        murs.centre = Some(ici);
        murs.taches.retain(|k, _| voulues.contains(k));
        let parties: Vec<_> = murs.cellules.keys().filter(|k| !voulues.contains(k)).copied().collect();
        for k in parties {
            for e in murs.cellules.remove(&k).unwrap_or_default() {
                commands.entity(e).despawn();
            }
        }
        let mut a_creer: Vec<_> = voulues.into_iter().filter(|k| !murs.cellules.contains_key(k) && !murs.taches.contains_key(k)).collect();
        let d = |k: &(i32, i32)| Vec2::new((k.0 as f32 + 0.5) * MAILLE, (k.1 as f32 + 0.5) * MAILLE).distance_squared(ici);
        a_creer.sort_by(|a, b| d(b).total_cmp(&d(a)));
        murs.a_creer = a_creer;
    }

    // Cellules calculées à part (avec leurs boîtes englobantes) ; posées ici.
    if let Some((_, mv, rs)) = copie.as_ref() {
        let region = crate::region::r();
        while murs.taches.len() < 3 {
            let Some(k) = murs.a_creer.pop() else { break };
            let (mv, rs) = (mv.clone(), rs.clone());
            let t = AsyncComputeTaskPool::get().spawn(async move {
                crate::region::avec_region(region, || cellule(&mv, &rs, k).map(|m| m.map(|m| { let b = m.compute_aabb().unwrap_or_default(); (m, b) })))
            });
            murs.taches.insert(k, t);
        }
    }
    let prete = murs.taches.iter_mut().find_map(|(k, t)| block_on(future::poll_once(t)).map(|r| (*k, r)));
    let Some((k, [crepi, tole, sols])) = prete else { return };
    murs.taches.remove(&k);
    let (mc, mp, ms) = murs
        .mats
        .get_or_insert_with(|| {
            let crepi = materials.add(StandardMaterial {
                base_color_texture: Some(images.add(image_crepi())),
                perceptual_roughness: 0.95,
                ..default()
            });
            let tole = materials.add(StandardMaterial {
                base_color_texture: Some(images.add(image_portail())),
                metallic: 0.55,
                perceptual_roughness: 0.5,
                ..default()
            });
            let cour = materials.add(StandardMaterial {
                base_color_texture: Some(images.add(image_cour())),
                perceptual_roughness: 1.0,
                reflectance: 0.3,
                ..default()
            });
            (crepi, tole, cour)
        })
        .clone();
    let fin = RAYON + MAILLE * 0.75;
    let plage = VisibilityRange { start_margin: 0.0..0.0, end_margin: fin - 20.0..fin, use_aabb: false };
    let tr = Transform::from_translation(origine(k));
    let mut es = Vec::new();
    for (m, mat, nom) in [(crepi, mc, "Murs"), (tole, mp, "Portails"), (sols, ms, "Cours")] {
        if let Some((m, boite)) = m {
            let mut e = commands.spawn((crate::monde::Regional, Mesh3d(meshes.add(m)), MeshMaterial3d(mat), tr, boite, plage.clone(), Name::new(nom)));
            if nom == "Cours" {
                e.insert(bevy::pbr::NotShadowCaster);
            } else {
                e.insert(crate::collision::Solide::new(if nom == "Murs" { "un mur de clôture" } else { "un portail" }));
            }
            es.push(e.id());
        }
    }
    murs.cellules.insert(k, es);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn maison(c: Vec2, l: f32, w: f32) -> Empreinte {
        Empreinte { c, u: Vec2::X, w: Vec2::Y, l, w_: w }
    }

    fn murs(p: &[Piece]) -> Vec<Piece> {
        p.iter().filter(|p| !p.portail && p.epais == EPAIS).copied().collect()
    }

    #[test]
    fn mur_coupe_dans_l_emprise_d_une_rue() {
        // Mur est-ouest de 20 m traversé par une ruelle nord-sud (emprise 10 m) en x = 0.
        let p = Piece { a: Vec2::new(-10.0, 0.0), b: Vec2::new(10.0, 0.0), epais: EPAIS, haut: 2.4, portail: false };
        let t = [(Vec2::new(0.0, -50.0), Vec2::new(0.0, 50.0), 5.0)];
        let m = decouper(p, &t);
        assert_eq!(m.len(), 2, "{m:?}");
        for q in &m {
            assert!(q.a.x.abs() >= 4.7 && q.b.x.abs() >= 4.7, "{q:?}");
        }
        // Portail touché : retiré ; mur hors emprise : intact.
        assert!(decouper(Piece { portail: true, ..p }, &t).is_empty());
        let loin = [(Vec2::new(30.0, -50.0), Vec2::new(30.0, 50.0), 5.0)];
        assert_eq!(decouper(p, &loin), vec![p]);
    }

    #[test]
    fn maison_seule_entouree() {
        let e = maison(Vec2::ZERO, 5.0, 4.0);
        let p = cloture(&e, &[], None, 1).0;
        let m = murs(&p);
        assert_eq!(m.len(), 4, "{m:?}");
        // Tous les murs sont hors de la maison, à 2,25-3,75 m des façades.
        for w in &m {
            let mid = (w.a + w.b) / 2.0;
            assert!(mid.x.abs() > 5.0 + 2.2 || mid.y.abs() > 4.0 + 2.2, "{w:?}");
        }
        assert!(!p.iter().any(|p| p.portail));
    }

    #[test]
    fn portail_cote_rue_et_mur_avant_la_chaussee() {
        let e = maison(Vec2::ZERO, 5.0, 4.0);
        // Rue de quartier (classe 3) à 14 m au nord.
        let p = cloture(&e, &[], Some((Vec2::new(2.0, 14.0), 5.0)), 2).0;
        let portail: Vec<_> = p.iter().filter(|p| p.portail).collect();
        assert_eq!(portail.len(), 1);
        let y = portail[0].a.y;
        assert!(y > 4.0 && y <= 14.0 - 5.0 + 1e-3, "{y}");
        assert!((portail[0].a.distance(portail[0].b) - LARGEUR_PORTAIL).abs() < 1e-3);
    }

    #[test]
    fn mur_mitoyen_a_mi_chemin_et_facade_sur_rue_sans_mur() {
        let e = maison(Vec2::ZERO, 5.0, 4.0);
        // Voisin à l'est, façades à 4 m l'une de l'autre.
        let v = maison(Vec2::new(14.0, 0.0), 5.0, 4.0);
        // Route collée au sud : pas de place pour un mur.
        let p = cloture(&e, &[v], Some((Vec2::new(0.0, -8.0), 5.0)), 3).0;
        let m = murs(&p);
        let est: Vec<_> = m.iter().filter(|w| (w.a.x - w.b.x).abs() < 1e-3 && w.a.x > 0.0).collect();
        assert_eq!(est.len(), 1);
        assert!((est[0].a.x - (7.0 - JEU_VOISIN)).abs() < 1e-3, "{:?}", est[0]);
        assert!(!m.iter().any(|w| (w.a.y - w.b.y).abs() < 1e-3 && w.a.y < 0.0), "mur côté rue : {m:?}");
    }

    #[test]
    fn voisins_serres_mur_au_milieu_mitoyens_sans_mur() {
        let e = maison(Vec2::ZERO, 5.0, 4.0);
        // 1,2 m entre façades : mur à 0,35 m minimum.
        let p = cloture(&e, &[maison(Vec2::new(11.2, 0.0), 5.0, 4.0)], None, 4).0;
        assert!(murs(&p).iter().any(|w| (w.a.x - w.b.x).abs() < 1e-3 && w.a.x > 5.0 && w.a.x < 5.6));
        // Façades collées : pas de mur de ce côté.
        let p = cloture(&e, &[maison(Vec2::new(10.3, 0.0), 5.0, 4.0)], None, 4).0;
        assert!(!murs(&p).iter().any(|w| (w.a.x - w.b.x).abs() < 1e-3 && w.a.x > 5.0));
    }

    #[test]
    fn voisin_en_diagonale_ne_bloque_pas() {
        let e = maison(Vec2::ZERO, 5.0, 4.0);
        // Voisin au nord-est, surtout à l'est : le côté nord reste clos.
        let p = cloture(&e, &[maison(Vec2::new(12.0, 3.0), 5.0, 4.0)], None, 5).0;
        assert_eq!(murs(&p).len(), 4, "{p:?}");
    }

    #[test]
    fn cour_dans_les_murs_et_au_dessus_du_sol() {
        let e = maison(Vec2::ZERO, 5.0, 4.0);
        let (p, cour) = cloture(&e, &[], None, 1);
        let m = murs(&p);
        let max_x = m.iter().map(|w| w.a.x.max(w.b.x)).fold(f32::MIN, f32::max);
        assert!(cour.iter().all(|c| c.x < max_x && c.x > 5.0 || c.x < -5.0), "{cour:?}");
        let mut b = Bati::default();
        b.cour(cour, 0.12, |_| 10.0, [1.0; 4]);
        let mesh = b.maillage().unwrap();
        let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        assert!(pos.iter().all(|p| (p[1] - 10.12).abs() < 1e-4));
        // Triangles vus d'en haut (antihoraire en x / −z).
        let Some(Indices::U32(ix)) = mesh.indices() else { panic!() };
        let (a, b2, c) = (Vec3::from(pos[ix[0] as usize]), Vec3::from(pos[ix[1] as usize]), Vec3::from(pos[ix[2] as usize]));
        assert!((b2 - a).cross(c - a).y > 0.0);
    }

    #[test]
    fn maillage_d_une_piece() {
        let mut b = Bati::default();
        b.piece(&Piece { a: Vec2::ZERO, b: Vec2::new(3.0, 0.0), epais: 0.2, haut: 2.4, portail: false }, 0.0, 2.4, [1.0; 4]);
        let m = b.maillage().unwrap();
        assert_eq!(m.count_vertices(), 20);
        // Normale de la face longue sud : vers le sud (z Bevy positif).
        let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(n)) = m.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
        assert!(n[0][2] > 0.9 || n[0][2] < -0.9, "{:?}", n[0]);
    }
}

