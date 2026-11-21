//! Région de Brazzaville : fleuve Congo, Pool Malebo, Brazzaville et Kinshasa.
//!
//! - L'eau vient d'OpenStreetMap (© contributeurs OpenStreetMap, ODbL 1.0) :
//!   `tools/gen_region.py` en tire une grille de distance signée au rivage
//!   (`assets/regions/brazzaville/eau.bin`, 800 × 600 mailles de 60 m),
//!   embarquée dans le binaire : la physique et l'affichage lisent la même.
//! - Les villes procédurales (densité autour de centres réels) servent de fond
//!   partout ; là où un chunk OSM est chargé (`carte.rs`), la tuile s'efface
//!   au profit des vrais bâtiments et routes. Monuments : `carte.rs`.
//!
//! Repère : mètres depuis l'aérodrome FCBB (nord, est), comme `fdm`.

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::aerodrome::{airfield_distance, in_approach_funnel};
use crate::world::{smoothstep, terrain_height};

/// Coordonnées de FCBB (Wikipedia « Maya-Maya Airport »).
pub(crate) const LAT0: f64 = -4.25167;
pub(crate) const LON0: f64 = 15.25306;
/// Niveau du fleuve / Pool Malebo (m) : ≈ 270–272 m (Wikipedia « Pool Malebo »).
pub(crate) const WATER_LEVEL_M: f32 = 271.0;

/// Grille d'eau (identique à `tools/gen_region.py`).
const E0: f32 = -14000.0;
const N0: f32 = -18000.0;
const CELL: f32 = 60.0;
const NX: usize = 800;
const NY: usize = 600;
static WATER_GRID: &[u8] = include_bytes!("../../../assets/regions/brazzaville/eau.bin");

/// Étendue de la région couverte par le relief détaillé (m) : [ouest, est], [sud, nord].
pub(crate) const REGION_E: [f32; 2] = [E0, E0 + CELL * NX as f32];
pub(crate) const REGION_N: [f32; 2] = [N0, N0 + CELL * NY as f32];

/// (latitude, longitude) en degrés → (nord, est) en mètres depuis FCBB.
pub(crate) fn geo_to_local(lat: f64, lon: f64) -> (f32, f32) {
    let north = (lat - LAT0) * 110_574.0;
    let east = (lon - LON0) * 111_320.0 * LAT0.to_radians().cos();
    (north as f32, east as f32)
}

fn grid_at(i: usize, j: usize) -> f32 {
    WATER_GRID[j * NX + i] as f32 * 8.0 - 500.0
}

/// Distance signée au rivage (m) : > 0 sur terre, < 0 dans l'eau. Hors de la
/// grille : terre lointaine.
pub(crate) fn shore_distance(north: f32, east: f32) -> f32 {
    debug_assert_eq!(WATER_GRID.len(), NX * NY, "eau.bin ne correspond pas à la grille");
    let x = (east - E0) / CELL - 0.5;
    let y = (north - N0) / CELL - 0.5;
    if x < 0.0 || y < 0.0 || x >= (NX - 1) as f32 || y >= (NY - 1) as f32 {
        return 1540.0;
    }
    let (i, j) = (x as usize, y as usize);
    let (fx, fy) = (x - i as f32, y - j as f32);
    let a = grid_at(i, j) + (grid_at(i + 1, j) - grid_at(i, j)) * fx;
    let b = grid_at(i, j + 1) + (grid_at(i + 1, j + 1) - grid_at(i, j + 1)) * fx;
    a + (b - a) * fy
}

/// Applique le fleuve à une altitude « naturelle » : berges qui descendent sur
/// ~1,2 km jusqu'au niveau de l'eau, lit sous la surface.
pub(crate) fn with_river(natural: f32, north: f32, east: f32) -> f32 {
    let s = shore_distance(north, east);
    if s >= 0.0 {
        let shore = WATER_LEVEL_M + 1.0;
        shore + (natural - shore) * smoothstep(0.0, 1200.0, s)
    } else {
        WATER_LEVEL_M - 2.0 - (-s).min(400.0) * 0.02
    }
}

// ---------------------------------------------------------------------------
// Villes.
// ---------------------------------------------------------------------------

/// Centre urbain : position réelle (lat, lon), rayon (m), densité au centre.
struct Centre {
    lat: f64,
    lon: f64,
    rayon: f32,
    densite: f32,
}

/// Quartiers (positions publiques approximatives) : Brazzaville Plateau
/// (tour Nabemba), Poto-Poto/Moungali, Ouenzé, Bacongo/Makélékélé au sud,
/// Mfilou à l'ouest, Talangaï au nord — l'aéroport est enclavé dans la
/// ville ; Kinshasa Gombe (Wikipedia), Kinshasa centre-sud, Limete/Masina.
const CENTRES: &[Centre] = &[
    Centre { lat: -4.2721, lon: 15.2891, rayon: 4500.0, densite: 1.0 },
    Centre { lat: -4.2600, lon: 15.2750, rayon: 3500.0, densite: 0.9 },
    Centre { lat: -4.2450, lon: 15.2750, rayon: 3000.0, densite: 0.9 },
    Centre { lat: -4.2900, lon: 15.2550, rayon: 3500.0, densite: 0.9 },
    Centre { lat: -4.2550, lon: 15.2250, rayon: 3000.0, densite: 0.75 },
    Centre { lat: -4.2150, lon: 15.2950, rayon: 4000.0, densite: 0.7 },
    Centre { lat: -4.3031, lon: 15.3033, rayon: 3500.0, densite: 1.0 },
    Centre { lat: -4.3600, lon: 15.3100, rayon: 9000.0, densite: 0.95 },
    Centre { lat: -4.3800, lon: 15.3900, rayon: 8000.0, densite: 0.85 },
];

/// Centres d'affaires (immeubles hauts) : Plateau de Brazzaville, Gombe.
const CENTRES_AFFAIRES: &[(f64, f64)] = &[(-4.2700, 15.2850), (-4.3031, 15.3033)];

/// Tour Nabemba (Brazzaville) : 106 m (Wikipedia « Nabemba Tower ») — repère des tests.
#[cfg(test)]
pub(crate) const NABEMBA: (f64, f64, f32) = (-4.27212, 15.2891, 106.0);

fn hash(i: i32, j: i32, seed: u32) -> f32 {
    let mut h = (i as u32).wrapping_mul(374_761_393) ^ (j as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xff_ffff) as f32 / 16_777_215.0
}

/// Densité urbaine (0..1) : villes sur la terre ferme, hors aérodrome.
pub(crate) fn urban_density(north: f32, east: f32) -> f32 {
    if shore_distance(north, east) < 80.0 || airfield_distance(north, east) < 200.0 {
        return 0.0;
    }
    let mut d: f32 = 0.0;
    for c in CENTRES {
        let (cn, ce) = geo_to_local(c.lat, c.lon);
        let r = ((north - cn).powi(2) + (east - ce).powi(2)).sqrt() / c.rayon;
        if r < 1.0 {
            d = d.max(c.densite * (1.0 - r).powf(0.6));
        }
    }
    // Quartiers moins denses par endroits (parcs, ravins, terrains vagues).
    let (i, j) = ((east / 700.0).floor() as i32, (north / 700.0).floor() as i32);
    d * (0.55 + 0.45 * hash(i, j, 77))
}

fn near_business(north: f32, east: f32) -> f32 {
    CENTRES_AFFAIRES
        .iter()
        .map(|&(lat, lon)| {
            let (cn, ce) = geo_to_local(lat, lon);
            1.0 - smoothstep(300.0, 1500.0, ((north - cn).powi(2) + (east - ce).powi(2)).sqrt())
        })
        .fold(0.0, f32::max)
}

/// Accumulateur de pavés colorés (murs + toit) en un seul maillage.
#[derive(Default)]
struct Blocks {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Blocks {
    /// Pavé posé au sol en `c` (coordonnées Bevy), tailles `s`, tourné de `yaw`.
    fn add(&mut self, c: Vec3, s: Vec3, yaw: f32, wall: [f32; 4], roof: [f32; 4]) {
        let r = Quat::from_rotation_y(yaw);
        let h = Vec3::new(s.x / 2.0, 0.0, s.z / 2.0);
        // 5 faces : toit + 4 murs (le dessous ne se voit jamais).
        let faces: [(Vec3, [Vec3; 4], [f32; 4]); 5] = [
            (Vec3::Y, [Vec3::new(-h.x, s.y, -h.z), Vec3::new(-h.x, s.y, h.z), Vec3::new(h.x, s.y, h.z), Vec3::new(h.x, s.y, -h.z)], roof),
            (Vec3::Z, [Vec3::new(-h.x, 0.0, h.z), Vec3::new(h.x, 0.0, h.z), Vec3::new(h.x, s.y, h.z), Vec3::new(-h.x, s.y, h.z)], wall),
            (Vec3::NEG_Z, [Vec3::new(h.x, 0.0, -h.z), Vec3::new(-h.x, 0.0, -h.z), Vec3::new(-h.x, s.y, -h.z), Vec3::new(h.x, s.y, -h.z)], wall),
            (Vec3::X, [Vec3::new(h.x, 0.0, h.z), Vec3::new(h.x, 0.0, -h.z), Vec3::new(h.x, s.y, -h.z), Vec3::new(h.x, s.y, h.z)], wall),
            (Vec3::NEG_X, [Vec3::new(-h.x, 0.0, -h.z), Vec3::new(-h.x, 0.0, h.z), Vec3::new(-h.x, s.y, h.z), Vec3::new(-h.x, s.y, -h.z)], wall),
        ];
        for (n, quad, color) in faces {
            let i0 = self.pos.len() as u32;
            let nn = r * n;
            for v in quad {
                self.pos.push((c + r * v).to_array());
                self.nor.push(nn.to_array());
                self.col.push(color);
            }
            self.idx.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0, i0 + 2, i0 + 3]);
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Couleurs de murs (enduits clairs, pastels) et de toits (tôle rouillée, grise).
const WALLS: [[f32; 4]; 5] = [
    [0.86, 0.83, 0.76, 1.0],
    [0.80, 0.74, 0.62, 1.0],
    [0.74, 0.78, 0.80, 1.0],
    [0.88, 0.80, 0.70, 1.0],
    [0.70, 0.66, 0.60, 1.0],
];
const ROOFS: [[f32; 4]; 4] = [[0.52, 0.30, 0.20, 1.0], [0.45, 0.45, 0.46, 1.0], [0.60, 0.40, 0.28, 1.0], [0.36, 0.34, 0.33, 1.0]];

/// Taille d'une tuile de ville (m) = taille des chunks OSM (`carte.rs`) : un
/// maillage par tuile, masqué quand le chunk OSM correspondant est chargé.
const TILE: f32 = 3000.0;

/// Tuile de ville procédurale (cx, cy), même grille que les chunks OSM.
#[derive(Component)]
pub(crate) struct TuileProcedurale(pub(crate) i32, pub(crate) i32);
/// Pas de la grille de placement des bâtiments (m).
const LOT: f32 = 50.0;

/// Construit Brazzaville et Kinshasa (pavés regroupés par tuile) et la tour Nabemba.
pub(crate) fn setup_region(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let city_mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.85, ..default() });
    let (tx0, tx1) = ((REGION_E[0] / TILE).floor() as i32, (REGION_E[1] / TILE).ceil() as i32);
    let (ty0, ty1) = ((REGION_N[0] / TILE).floor() as i32, (REGION_N[1] / TILE).ceil() as i32);
    let mut count = 0usize;
    // Outil de dev : `ACADEMIE_VILLE_PROC=0` désactive la ville procédurale.
    let (ty0, ty1) = if std::env::var("ACADEMIE_VILLE_PROC").as_deref() == Ok("0") { (0, 0) } else { (ty0, ty1) };
    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            let (e_min, n_min) = (tx as f32 * TILE, ty as f32 * TILE);
            let mut b = Blocks::default();
            let lots = (TILE / LOT) as i32;
            for lj in 0..lots {
                for li in 0..lots {
                    let (gi, gj) = (tx * lots + li, ty * lots + lj);
                    let east = e_min + (li as f32 + 0.2 + 0.6 * hash(gi, gj, 1)) * LOT;
                    let north = n_min + (lj as f32 + 0.2 + 0.6 * hash(gi, gj, 2)) * LOT;
                    let dens = urban_density(north, east);
                    if dens <= 0.0 || hash(gi, gj, 3) > dens * 0.95 {
                        continue;
                    }
                    let biz = near_business(north, east);
                    // Quelques immeubles seulement (le Plateau compte peu de tours).
                    let tall = hash(gi, gj, 4) < biz * 0.15;
                    let mut h = if tall { 12.0 + 23.0 * hash(gi, gj, 5) } else { 3.5 + 4.0 * hash(gi, gj, 5) };
                    if in_approach_funnel(north, east) {
                        h = h.min(8.0);
                    }
                    let (w, d) = if tall {
                        (18.0 + 14.0 * hash(gi, gj, 6), 18.0 + 14.0 * hash(gi, gj, 7))
                    } else {
                        (8.0 + 12.0 * hash(gi, gj, 6), 8.0 + 10.0 * hash(gi, gj, 7))
                    };
                    let ground = terrain_height(north, east);
                    let yaw = (hash(gi, gj, 8) - 0.5) * 0.3;
                    let wall = WALLS[(hash(gi, gj, 9) * WALLS.len() as f32) as usize % WALLS.len()];
                    let roof = if tall { [0.55, 0.57, 0.60, 1.0] } else { ROOFS[(hash(gi, gj, 10) * ROOFS.len() as f32) as usize % ROOFS.len()] };
                    b.add(Vec3::new(east, ground - 0.5, -north), Vec3::new(w, h + 0.5, d), yaw, wall, roof);
                    count += 1;
                }
            }
            if !b.idx.is_empty() {
                commands.spawn((
                    Mesh3d(meshes.add(b.mesh())),
                    MeshMaterial3d(city_mat.clone()),
                    NotShadowCaster,
                    TuileProcedurale(tx, ty),
                    Name::new("Ville procédurale"),
                ));
            }
        }
    }

    // (Les monuments, dont la tour Nabemba, sont placés par `carte.rs` d'après pois.json.)
    info!("région : {count} bâtiments procéduraux (Brazzaville, Kinshasa)");

    // Fleuve et Pool Malebo : un grand plan d'eau au niveau du fleuve ; le
    // relief le recouvre partout ailleurs.
    let water = materials.add(StandardMaterial {
        base_color: Color::srgb(0.26, 0.27, 0.20),
        perceptual_roughness: 0.08,
        reflectance: 0.6,
        ..default()
    });
    let (cx, cz) = ((REGION_E[0] + REGION_E[1]) / 2.0, -(REGION_N[0] + REGION_N[1]) / 2.0);
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(REGION_E[1] - REGION_E[0], REGION_N[1] - REGION_N[0]))),
        MeshMaterial3d(water),
        Transform::from_xyz(cx, WATER_LEVEL_M, cz),
        NotShadowCaster,
    ));
}

/// Teinte du sol selon la région : sol urbain (latérite, toits, cours), berges vertes.
pub(crate) fn ground_tint(north: f32, east: f32, base: [f32; 4]) -> [f32; 4] {
    let s = shore_distance(north, east);
    let mut c = base;
    // Forêt-galerie / herbes hautes le long du fleuve.
    let green = 1.0 - smoothstep(0.0, 400.0, s.max(0.0));
    let g = [0.30, 0.42, 0.20];
    for k in 0..3 {
        c[k] += (g[k] - c[k]) * green * 0.7;
    }
    let u = urban_density(north, east);
    let city = [0.58, 0.46, 0.36];
    for k in 0..3 {
        c[k] += (city[k] - c[k]) * u.min(1.0) * 0.8;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grille_d_eau_complete() {
        assert_eq!(WATER_GRID.len(), NX * NY);
    }

    #[test]
    fn aerodrome_sur_terre_fleuve_au_bord_de_brazzaville() {
        // FCBB est à ~4 km du fleuve, sur la terre ferme (la grille plafonne
        // la distance à 1 540 m).
        assert!(shore_distance(0.0, 0.0) >= 1500.0, "{}", shore_distance(0.0, 0.0));
        // La tour Nabemba est au bord du fleuve (quelques centaines de m).
        let (n, e) = geo_to_local(NABEMBA.0, NABEMBA.1);
        let s = shore_distance(n, e);
        assert!((0.0..1000.0).contains(&s), "Nabemba : {s}");
        // Entre Brazzaville et Kinshasa (Gombe), on traverse le fleuve.
        let (gn, ge) = geo_to_local(-4.3031, 15.3033);
        let mid = ((n + gn) / 2.0, (e + ge) / 2.0);
        assert!(shore_distance(mid.0, mid.1) < 0.0, "milieu du fleuve");
        // Le Pool Malebo (centre, Wikipedia) est de l'eau ou une île : on vérifie
        // un point en eau libre au sud de l'île Mbamou.
        let (pn, pe) = geo_to_local(-4.31, 15.42);
        assert!(shore_distance(pn, pe) < 0.0, "Pool Malebo");
    }

    #[test]
    fn amerrissage_a_la_surface_du_fleuve() {
        // Au milieu du fleuve : le lit est sous l'eau, mais la physique pose
        // l'avion à la surface.
        let (n, e) = geo_to_local(-4.31, 15.42);
        assert!(terrain_height(n, e) < WATER_LEVEL_M);
        assert_eq!(crate::world::ground_height(n, e), WATER_LEVEL_M);
        // À FCBB, la piste reste à l'élévation du terrain.
        assert_eq!(crate::world::ground_height(0.0, 0.0), crate::world::FIELD_ELEV_M);
    }

    #[test]
    fn geo_vers_local() {
        let (n, e) = geo_to_local(LAT0, LON0);
        assert!(n.abs() < 1e-3 && e.abs() < 1e-3);
        let (n, e) = geo_to_local(LAT0 + 0.01, LON0 + 0.01);
        assert!((n - 1105.7).abs() < 1.0 && (e - 1110.1).abs() < 2.0, "{n} {e}");
    }

    #[test]
    fn villes_hors_eau_et_hors_aerodrome() {
        assert_eq!(urban_density(0.0, 0.0), 0.0);
        let (n, e) = geo_to_local(-4.27, 15.27);
        assert!(urban_density(n, e) > 0.2);
    }
}
