//! Ronds-points de Brazzaville à leur vraie place : les tronçons OSM
//! « junction=roundabout » (routes.bin, drapeau rond-point) sont regroupés en
//! anneaux ; le centre et le rayon viennent de leur tracé, le terre-plein
//! central est l'intérieur de l'anneau moins la demi-chaussée.
//!
//! Terre-plein générique, comme on en voit à Brazzaville : bordure peinte en
//! noir et blanc, gazon ; sur les grands, un socle en béton et un mât
//! d'éclairage, des massifs autour. (Aucun monument particulier n'est
//! reproduit : ceux qui sont modélisés à part le sont dans `carte.rs`.)
//!
//! La voiture du joueur ne traverse pas le terre-plein (`trajet.rs`).

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::view::VisibilityRange;

/// Terre-plein d'un rond-point.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ile {
    /// Centre (est, nord).
    pub(crate) centre: Vec2,
    /// Rayon (m) du terre-plein (bordure comprise).
    pub(crate) rayon: f32,
}

/// Rayon minimal (m) d'un terre-plein dessiné (en dessous : mini-giratoire).
const RAYON_MIN: f32 = 1.5;
/// Hauteur (m) de la bordure au-dessus de la chaussée (au-dessus des
/// trottoirs, +0,15 m, et des écarts de pose entre Blender et le jeu).
const BORDURE: f32 = 0.42;
/// Largeur (m) de la bordure.
const LARGEUR_BORDURE: f32 = 0.35;

/// Anneaux de ronds-points : tronçons giratoires reliés par leurs extrémités ;
/// gardés s'ils font presque le tour (≥ 300°) et sont à peu près ronds.
pub(crate) fn iles(voies: &[crate::trafic::Voie]) -> Vec<Ile> {
    let cle = |p: Vec2| ((p.x * 2.0).round() as i32, (p.y * 2.0).round() as i32);
    let giratoires: Vec<usize> = (0..voies.len()).filter(|&i| voies[i].giratoire && voies[i].pts.len() >= 2).collect();
    // Union-find sur les tronçons qui partagent une extrémité.
    let mut parent: Vec<usize> = (0..giratoires.len()).collect();
    fn racine(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let mut par_bout: HashMap<(i32, i32), usize> = HashMap::new();
    for (k, &i) in giratoires.iter().enumerate() {
        let v = &voies[i];
        for p in [v.pts[0], *v.pts.last().unwrap()] {
            if let Some(&autre) = par_bout.get(&cle(p)) {
                let (a, b) = (racine(&mut parent, k), racine(&mut parent, autre));
                parent[a] = b;
            } else {
                par_bout.insert(cle(p), k);
            }
        }
    }
    let mut groupes: HashMap<usize, Vec<usize>> = HashMap::new();
    for k in 0..giratoires.len() {
        let r = racine(&mut parent, k);
        groupes.entry(r).or_default().push(giratoires[k]);
    }
    let mut out = Vec::new();
    for membres in groupes.values() {
        // Centre : moyenne des milieux de segments pondérée par leur longueur.
        let (mut somme, mut long, mut larg) = (Vec2::ZERO, 0.0_f32, 0.0_f32);
        for &i in membres {
            larg = larg.max(voies[i].largeur);
            for s in voies[i].pts.windows(2) {
                let l = s[0].distance(s[1]);
                somme += (s[0] + s[1]) / 2.0 * l;
                long += l;
            }
        }
        if long < 10.0 {
            continue;
        }
        let c = somme / long;
        let pts: Vec<Vec2> = membres.iter().flat_map(|&i| voies[i].pts.iter().copied()).collect();
        let ds: Vec<f32> = pts.iter().map(|p| p.distance(c)).collect();
        let rm = ds.iter().sum::<f32>() / ds.len() as f32;
        let ecart = (ds.iter().map(|d| (d - rm).powi(2)).sum::<f32>() / ds.len() as f32).sqrt();
        // (Un grand anneau de plus de 70 m de rayon est une rue qui fait le tour d'un îlot.)
        if !(3.0..=70.0).contains(&rm) || ecart > 0.3 * rm {
            continue;
        }
        // Couverture angulaire (secteurs de 10°).
        let mut secteurs = [false; 36];
        for &i in membres {
            for s in voies[i].pts.windows(2) {
                let n = (s[0].distance(s[1]) / 1.0).ceil().max(1.0) as usize;
                for k in 0..=n {
                    let d = s[0].lerp(s[1], k as f32 / n as f32) - c;
                    let a = d.y.atan2(d.x).to_degrees().rem_euclid(360.0);
                    secteurs[(a / 10.0) as usize % 36] = true;
                }
            }
        }
        if secteurs.iter().filter(|&&x| x).count() < 30 {
            continue;
        }
        // Jusqu'au bord de la chaussée (léger recouvrement : pas de jour entre les deux).
        let rayon = rm - larg / 2.0 + 0.5;
        if rayon >= RAYON_MIN {
            out.push(Ile { centre: c, rayon });
        }
    }
    out.sort_by(|a, b| a.centre.x.total_cmp(&b.centre.x).then(a.centre.y.total_cmp(&b.centre.y)));
    out
}

/// Terre-pleins de la région active (calculés une fois par région).
pub(crate) fn toutes() -> &'static [Ile] {
    static ILES: std::sync::Mutex<Vec<(&'static str, &'static [Ile])>> = std::sync::Mutex::new(Vec::new());
    let id: &'static str = &crate::region::r().id;
    let mut c = ILES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, v)) = c.iter().find(|(i, _)| *i == id) {
        return v;
    }
    let v: &'static [Ile] = Box::leak(iles(&crate::trafic::lire_routes(crate::trafic::routes())).into_boxed_slice());
    c.push((id, v));
    v
}

/// Terre-pleins (centre, rayon) à moins de `r` m de `p` : obstacles de la voiture.
pub(crate) fn iles_proches(p: Vec2, r: f32) -> Vec<(Vec2, f32)> {
    toutes().iter().filter(|i| i.centre.distance(p) < r + i.rayon).map(|i| (i.centre, i.rayon)).collect()
}

fn hash(a: i32, b: i32) -> f32 {
    crate::decor::hash(a, b, 9_173)
}

fn lin(c: [f32; 3]) -> [f32; 4] {
    let l = Color::srgb(c[0], c[1], c[2]).to_linear();
    [l.red, l.green, l.blue, 1.0]
}

/// Maillage en couleurs de sommet, relatif au centre de l'île (Bevy).
#[derive(Default)]
struct Bati {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Bati {
    fn tri(&mut self, p: [Vec3; 3], n: Vec3, c: [f32; 4]) {
        let o = self.pos.len() as u32;
        for q in p {
            self.pos.push(q.to_array());
            self.nor.push(n.to_array());
            self.col.push(c);
        }
        self.idx.extend([o, o + 1, o + 2]);
    }

    fn quad(&mut self, p: [Vec3; 4], c: [f32; 4]) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        self.tri([p[0], p[1], p[2]], n, c);
        self.tri([p[0], p[2], p[3]], n, c);
    }

    /// Prisme à `n` côtés (rayon `r`, du bas `y0` au haut `y1`), centré en `c`.
    fn prisme(&mut self, c: Vec3, r: f32, y0: f32, y1: f32, n: usize, coul: [f32; 4]) {
        for k in 0..n {
            let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
            let (p0, p1) = (c + Vec3::new(a0.cos() * r, 0.0, -a0.sin() * r), c + Vec3::new(a1.cos() * r, 0.0, -a1.sin() * r));
            self.quad([p0 + Vec3::Y * y0, p1 + Vec3::Y * y0, p1 + Vec3::Y * y1, p0 + Vec3::Y * y1], coul);
            self.tri([c + Vec3::Y * y1, p0 + Vec3::Y * y1, p1 + Vec3::Y * y1], Vec3::Y, coul);
        }
    }

    fn maillage(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Terre-plein : bordure peinte, gazon bombé, socle et mât sur les grands.
/// `h(p)` : hauteur de la chaussée en (est, nord) ; positions relatives à `h0`.
fn terre_plein(ile: &Ile, n_ile: i32, h: impl Fn(Vec2) -> f32, h0: f32) -> Mesh {
    let mut b = Bati::default();
    let r = ile.rayon;
    let n = ((std::f32::consts::TAU * r / 1.2).ceil() as usize).clamp(16, 160);
    // Nombre pair de segments : la peinture alterne noir et blanc.
    let n = n + n % 2;
    let (blanc, noir) = (lin([0.86, 0.86, 0.82]), lin([0.08, 0.08, 0.08]));
    let gazon = |k: i32| lin([0.20 + 0.05 * hash(n_ile, k), 0.38 + 0.08 * hash(k, n_ile), 0.14]);
    let point = |k: usize, rr: f32| {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        Vec2::new(a.cos(), a.sin()) * rr
    };
    let monde = |d: Vec2, dessus: f32| Vec3::new(d.x, h(ile.centre + d) - h0 + dessus, -d.y);
    let ri = (r - LARGEUR_BORDURE).max(0.5);
    for k in 0..n {
        let (a, c) = (point(k, r), point(k + 1, r));
        let (ai, ci) = (point(k, ri), point(k + 1, ri));
        let peinture = if k % 2 == 0 { blanc } else { noir };
        // Flanc extérieur (de sous la chaussée au haut de la bordure) et dessus.
        b.quad([monde(c, -0.15), monde(a, -0.15), monde(a, BORDURE), monde(c, BORDURE)], peinture);
        b.quad([monde(a, BORDURE), monde(ai, BORDURE), monde(ci, BORDURE), monde(c, BORDURE)], peinture);
        // Gazon : éventail jusqu'au centre, légèrement bombé.
        let bombe = (0.08 * r).min(0.6);
        let centre = monde(Vec2::ZERO, BORDURE - 0.04 + bombe);
        let g = gazon(k as i32);
        let (ga, gc) = (monde(ai, BORDURE - 0.04), monde(ci, BORDURE - 0.04));
        // Sens de parcours qui fait regarder le gazon vers le ciel.
        let nrm = (gc - centre).cross(ga - centre).normalize_or(Vec3::Y);
        if nrm.y >= 0.0 {
            b.tri([centre, gc, ga], nrm, g);
        } else {
            b.tri([centre, ga, gc], -nrm, g);
        }
    }
    let haut = BORDURE + (0.08 * r).min(0.6);
    if r >= 6.0 {
        // Socle en béton, mât d'éclairage et ses quatre lanternes.
        let beton = lin([0.70, 0.69, 0.66]);
        let socle = (0.22 * r).clamp(1.2, 3.0);
        let c = monde(Vec2::ZERO, 0.0);
        b.prisme(c, socle, haut - 0.3, haut + 0.5, 8, beton);
        b.prisme(c, socle * 0.7, haut + 0.5, haut + 0.9, 8, lin([0.80, 0.79, 0.76]));
        let mat = lin([0.45, 0.46, 0.47]);
        b.prisme(c, 0.18, haut + 0.9, haut + 14.0, 8, mat);
        for k in 0..4 {
            let a = k as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
            let d = Vec3::new(a.cos(), 0.0, -a.sin());
            b.prisme(c + d * 1.1 + Vec3::Y * (haut + 13.6), 0.35, 0.0, 0.25, 6, lin([0.25, 0.25, 0.26]));
            b.prisme(c + d * 0.55 + Vec3::Y * (haut + 13.75), 0.06, 0.0, 0.08, 4, mat);
        }
    }
    if r >= 9.0 {
        // Massifs de buissons sur l'anneau de gazon.
        let m = ((r * 0.8) as usize).clamp(6, 24);
        for k in 0..m {
            let a = (k as f32 + 0.5 * hash(n_ile, 100 + k as i32)) / m as f32 * std::f32::consts::TAU;
            let rr = r * (0.55 + 0.2 * hash(n_ile, 200 + k as i32));
            let p = Vec2::new(a.cos(), a.sin()) * rr;
            let s = 0.6 + 0.5 * hash(n_ile, 300 + k as i32);
            let feuillage = lin([0.10 + 0.05 * hash(k as i32, 7), 0.28 + 0.08 * hash(k as i32, 8), 0.10]);
            b.prisme(monde(p, BORDURE), s, 0.0, s * 1.3, 6, feuillage);
        }
    }
    b.maillage()
}

/// Pose les terre-pleins de tous les ronds-points (une entité par rond-point).
/// Terre-pleins préparés (maillage, position) par région.
type TerrePleins = Vec<(Mesh, Vec3)>;
static PRETS: std::sync::Mutex<Vec<(String, TerrePleins)>> = std::sync::Mutex::new(Vec::new());

fn calculer() -> TerrePleins {
    let iles = toutes();
    // Hauteur de chaussée « en ville » partout : au bord de l'aérodrome la
    // chaussée est abaissée avec la photo (rues.rs), le terre-plein passerait dessous.
    let h = |p: Vec2| crate::rues::hauteur_chaussee(p.y, p.x).max(crate::world::terrain_mesh_height(p.y, p.x) + crate::rues::CHAUSSEE_DESSUS);
    let mut sortie = Vec::with_capacity(iles.len());
    for (k, ile) in iles.iter().enumerate() {
        if crate::aerodrome::airfield_distance(ile.centre.y, ile.centre.x) <= 0.0 {
            continue;
        }
        let h0 = h(ile.centre);
        sortie.push((terre_plein(ile, k as i32, h, h0), Vec3::new(ile.centre.x, h0, -ile.centre.y)));
    }
    sortie
}

/// Prépare les terre-pleins de `region` (fil à part).
pub(crate) fn precharger(region: &'static crate::region::Region) {
    let t = crate::region::avec_region(region, calculer);
    PRETS.lock().unwrap_or_else(|e| e.into_inner()).push((region.id.clone(), t));
}

pub(crate) fn setup_ronds_points(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let id = &crate::region::r().id;
    let pret = {
        let mut l = PRETS.lock().unwrap_or_else(|e| e.into_inner());
        let x = l.iter().position(|(i, _)| i == id).map(|k| l.swap_remove(k).1);
        l.clear();
        x
    };
    let terre_pleins = pret.unwrap_or_else(calculer);
    if terre_pleins.is_empty() {
        return;
    }
    // Deux faces : bordures et socles se voient de partout sans souci d'orientation.
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.85, double_sided: true, cull_mode: None, ..default() });
    let n = terre_pleins.len();
    for (m, p) in terre_pleins {
        commands.spawn((
            Mesh3d(meshes.add(m)),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(p),
            VisibilityRange { start_margin: 0.0..0.0, end_margin: 3000.0..3200.0, use_aabb: false },
            Name::new("Rond-point"),
        ));
    }
    info!("ronds-points : {n} terre-pleins posés");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ronds_points_de_brazzaville_a_leur_place() {
        let iles = toutes();
        // Une trentaine de ronds-points complets dans routes.bin (Moungali,
        // Poto-Poto, Mazala, Patte d'Oie, État-Major…).
        assert!(iles.len() >= 15, "{}", iles.len());
        for i in iles {
            assert!(i.rayon >= RAYON_MIN && i.rayon < 80.0, "{i:?}");
        }
    }
}
