//! Forêts et arbres du Congo entre les villes.
//!
//! Autour de la caméra, des cases de 1,5 km reçoivent des arbres (deux plans
//! croisés, `decor::maillage_imposteurs`) là où l'image satellite montre de la
//! végétation : forêt dense sur le vert sombre, arbres épars en savane, rien sur
//! l'eau, les villes et les aérodromes. Teinte de chaque arbre : celle de l'image
//! à son pied. Calcul dans des fils à part ; deux densités selon la distance.

use std::collections::HashMap;

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task};

use crate::camera::ChaseCam;
use crate::sol_national::{couvert, Lecteur};

const CASE: f32 = 1_500.0;
/// Rayons (m, × portée du préréglage) : arbres serrés, puis bouquets plus espacés.
const RAYON_PRES: f32 = 2_400.0;
const RAYON_LOIN: f32 = 6_000.0;
const ESPACE_PRES: f32 = 27.0;
const ESPACE_LOIN: f32 = 52.0;
/// Au-dessus de cette hauteur (m), les arbres ne se distinguent plus.
const PLAFOND: f32 = 3_200.0;

#[derive(Resource)]
struct Foret {
    mat: Handle<StandardMaterial>,
    cases: HashMap<(i32, i32), (Option<Entity>, bool)>,
    /// Cases de l'ancien repère, gardées jusqu'à être remplacées (entité, centre, âge).
    anciennes: Vec<(Entity, Vec2)>,
    depuis: f32,
    taches: HashMap<(i32, i32), (bool, Task<Option<Mesh>>)>,
}

/// Case d'arbres posée.
#[derive(Component)]
pub(crate) struct CaseForet;

pub(crate) struct ForetPlugin;

impl Plugin for ForetPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("ACADEMIE_SANS").unwrap_or_default().split(',').any(|x| x == "foret") {
            return;
        }
        app.add_systems(Startup, preparer).add_systems(Update, maj.run_if(crate::generique::scene_3d));
    }
}

fn preparer(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(images.add(crate::decor::texture_silhouette())),
        alpha_mode: AlphaMode::Mask(0.5),
        cull_mode: None,
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        ..default()
    });
    commands.insert_resource(Foret { mat, cases: HashMap::new(), anciennes: Vec::new(), depuis: 0.0, taches: HashMap::new() });
}

fn alea(i: i32, j: i32, s: u32) -> f32 {
    let mut h = (i as u32).wrapping_mul(374_761_393) ^ (j as u32).wrapping_mul(668_265_263) ^ s.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xff_ffff) as f32 / 16_777_215.0
}

/// Arbres d'une case. Grille géographique stable : un arbre garde sa place quelle
/// que soit la région active.
fn maillage_case(ci: i32, cj: i32, pres: bool) -> Option<Mesh> {
    let esp = if pres { ESPACE_PRES } else { ESPACE_LOIN };
    let (e0, n0) = (ci as f32 * CASE, cj as f32 * CASE);
    let nb = (CASE / esp) as i32;
    let mut l = Lecteur::default();
    let mut arbres = Vec::new();
    for b in 0..nb {
        for a in 0..nb {
            let (e, n) = (e0 + (a as f32 + 0.15 + 0.7 * alea(ci * nb + a, cj * nb + b, 1)) * esp, n0 + (b as f32 + 0.15 + 0.7 * alea(ci * nb + a, cj * nb + b, 2)) * esp);
            let (lat, lon) = crate::region::local_to_geo(n, e);
            let Some(c) = l.couleur(lat, lon) else { continue };
            let mut p = couvert(c);
            // Forêt-galerie : les rivières sont bordées d'arbres.
            if p < 0.55 && crate::sol_national::sur_riviere(lat, lon, 95.0) {
                p = 0.72;
            }
            if p < 0.4 {
                // Savane : les arbres se groupent en bosquets, quelques isolés.
                let (u, v) = ((lon as f32 * 28.0).rem_euclid(1.0), (lat as f32 * 28.0).rem_euclid(1.0));
                p = p * 0.22 + 0.8 * crate::world::smoothstep(0.56, 0.68, crate::decor::fbm(u, v, 6, 3, 91)) * (p / 0.4).min(1.0);
            }
            if alea(ci * nb + a, cj * nb + b, 3) > p {
                continue;
            }
            if crate::sol_national::sur_riviere(lat, lon, 14.0) {
                continue;
            }
            if crate::region::sur_eau(n, e) && crate::region::dans_region(n, e) {
                continue;
            }
            if crate::region::dans_region(n, e)
                && (crate::region::shore_distance(n, e) < 25.0 || crate::region::urban_density(n, e) > 0.12 || crate::aerodrome::airfield_distance(n, e) < 120.0)
            {
                continue;
            }
            let sol = crate::world::terrain_height(n, e);
            if sol < 1.5 {
                continue; // mer
            }
            let t = alea(ci * nb + a, cj * nb + b, 4);
            // Variété de la canopée : verts profonds, verts tendres, grands arbres pâles.
            // En savane, les bosquets sont d'un vert plus clair que la grande forêt.
            let genre = alea(ci * nb + a, cj * nb + b, 6);
            let genre = if couvert(c) < 0.4 { 0.45 + genre * 0.54 } else { genre };
            let (mut haut, teinte) = if genre > 0.992 {
                (1.35 * (22.0 + 16.0 * t), [0.20, 0.235, 0.13])
            } else if genre > 0.84 {
                (17.0 + 15.0 * t, [0.074, 0.144, 0.032])
            } else if genre > 0.42 {
                (15.0 + 15.0 * t, [0.037, 0.084, 0.019])
            } else {
                (14.0 + 14.0 * t, [0.030, 0.075, 0.020])
            };
            if !pres {
                haut *= 1.65;
            }
            let k = 0.8 + 0.45 * alea(ci * nb + a, cj * nb + b, 5);
            // L'image garde la main sur la teinte d'ensemble du lieu.
            let lieu = (0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]) / 90.0;
            let m = 1.25 * k * (0.75 + 0.4 * lieu.min(1.6));
            arbres.push((Vec3::new(e, sol - 3.0, -n), haut, t * std::f32::consts::TAU, [teinte[0] * m, teinte[1] * m, teinte[2] * m, 1.0]));
        }
    }
    (!arbres.is_empty()).then(|| crate::decor::maillage_imposteurs(&arbres))
}

#[allow(clippy::too_many_arguments)]
fn maj(
    mut commands: Commands,
    foret: Option<ResMut<Foret>>,
    mut meshes: ResMut<Assets<Mesh>>,
    gfx: Res<crate::render::Graphics>,
    cams: Query<&GlobalTransform, With<ChaseCam>>,
    generation: Res<crate::monde::Generation>,
    mut vue: Local<crate::monde::Generation>,
    time: Res<Time<Real>>,
    poses_t: Query<&Transform, With<CaseForet>>,
) {
    let (Some(mut f), Ok(cam)) = (foret, cams.get_single()) else { return };
    let f = &mut *f;
    if *vue != *generation {
        // Changement de repère : les arbres restent (décalés) jusqu'à leur remplacement.
        *vue = *generation;
        f.depuis = 0.0;
        for ((i, j), (e, _)) in f.cases.drain() {
            if let Some(e) = e {
                f.anciennes.push((e, Vec2::new((i as f32 + 0.5) * CASE, (j as f32 + 0.5) * CASE)));
            }
        }
        f.taches.clear();
    }
    f.depuis += time.delta_secs();
    let p = cam.translation();
    let (est, nord) = (p.x, -p.z);
    let portee = gfx.preset.portee();
    let (r_pres, r_loin) = (RAYON_PRES * portee, RAYON_LOIN * portee);
    let trop_haut = p.y - crate::world::terrain_height(nord, est) > PLAFOND;
    let ici = Vec2::new(est, nord);
    let centre = |i: i32, j: i32| Vec2::new((i as f32 + 0.5) * CASE, (j as f32 + 0.5) * CASE);

    // Anciennes cases : retirées dès que la case neuve au même endroit est prête.
    if !f.anciennes.is_empty() {
        let (cases, depuis) = (&f.cases, f.depuis);
        f.anciennes.retain(|&(e, c)| {
            let Ok(t) = poses_t.get(e) else { return false };
            let m = c + Vec2::new(t.translation.x, -t.translation.z);
            let cle = ((m.x / CASE).floor() as i32, (m.y / CASE).floor() as i32);
            if trop_haut || depuis > 15.0 || cases.contains_key(&cle) || m.distance(ici) > r_loin + CASE {
                commands.entity(e).despawn_recursive();
                false
            } else {
                true
            }
        });
    }

    // Retraits.
    f.cases.retain(|&(i, j), (e, _)| {
        let garde = !trop_haut && centre(i, j).distance(ici) < r_loin + CASE;
        if !garde {
            if let Some(e) = e {
                commands.entity(*e).despawn_recursive();
            }
        }
        garde
    });
    f.taches.retain(|&(i, j), _| !trop_haut && centre(i, j).distance(ici) < r_loin + CASE);

    // Résultats prêts.
    let prets: Vec<(i32, i32)> = f.taches.keys().copied().collect();
    let mut poses = 0;
    for k in prets {
        if poses >= 2 {
            break;
        }
        let Some((pres, t)) = f.taches.get_mut(&k) else { continue };
        let pres = *pres;
        let Some(m) = block_on(future::poll_once(t)) else { continue };
        f.taches.remove(&k);
        poses += 1;
        let e = m.map(|m| {
            commands
                .spawn((crate::monde::Regional, crate::monde::PaysageConserve, CaseForet, Mesh3d(meshes.add(m)), MeshMaterial3d(f.mat.clone()), Transform::default(), NotShadowCaster, Name::new("Forêt")))
                .id()
        });
        if let Some((Some(a), _)) = f.cases.insert(k, (e, pres)) {
            commands.entity(a).despawn_recursive();
        }
    }
    if trop_haut {
        return;
    }

    // Cases à faire, les plus proches d'abord.
    let r = (r_loin / CASE).ceil() as i32 + 1;
    let (ci, cj) = ((est / CASE).floor() as i32, (nord / CASE).floor() as i32);
    let mut a_faire: Vec<(f32, i32, i32, bool)> = Vec::new();
    for j in cj - r..=cj + r {
        for i in ci - r..=ci + r {
            let d = centre(i, j).distance(ici);
            if d >= r_loin {
                continue;
            }
            let actuelle = f.cases.get(&(i, j)).map(|x| x.1);
            // Hystérésis : on ne repasse au clairsemé qu'un peu plus loin.
            let pres = d < r_pres || (actuelle == Some(true) && d < r_pres + CASE * 0.5);
            if actuelle != Some(pres) && f.taches.get(&(i, j)).map(|t| t.0) != Some(pres) {
                a_faire.push((d, i, j, pres));
            }
        }
    }
    a_faire.sort_by(|a, b| a.0.total_cmp(&b.0));
    let pool = AsyncComputeTaskPool::get();
    for &(_, i, j, pres) in &a_faire {
        if f.taches.len() >= 6 {
            break;
        }
        f.taches.insert((i, j), (pres, pool.spawn(async move { maillage_case(i, j, pres) })));
    }
}
