//! Relief lointain : le Congo entre les villes (docs/monde-congo.md, étape M3).
//!
//! Hors de la région détaillée (relief à 80 m, sol Sentinel, chunks OSM), le
//! sol est fait de tuiles de 12 km (mailles de 400 m) chargées autour de la
//! caméra jusqu'à 72 km, au relief national Copernicus DEM (`region::relief_national`,
//! la même fonction que la physique via `world::terrain_height`). Couleurs :
//! forêt dense au nord, savane et forêts-galeries au sud, vallées plus vertes,
//! plateaux plus clairs. Une mer au niveau 0 s'étend sous tout (l'Atlantique
//! au-delà de la côte ; ailleurs le relief la recouvre).
//!
//! Sans relief national installé, rien n'est créé : render.rs garde son sol
//! lointain plat.

use std::collections::HashMap;

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task};

use crate::camera::ChaseCam;

/// Côté d'une tuile (m) et mailles par côté : 200 m près de l'avion (collines
/// et vallées dessinées), 500 m au loin.
const TUILE: f32 = 12_000.0;
const MAILLES_FIN: usize = 60;
const MAILLES_LOIN: usize = 24;
/// Passage au maillage fin / retour au maillage large (m, avec hystérésis).
const FIN_SOUS: f32 = 28_000.0;
const LARGE_AU_DELA: f32 = 36_000.0;
/// Jupe sous le bord des tuiles (m) : pas de fente entre deux finesses.
const JUPE: f32 = 80.0;
/// Rayon de chargement (m).
const RAYON: f32 = 72_000.0;
/// Tuiles créées au plus par image (pas d'à-coup au démarrage).
const PAR_IMAGE: usize = 2;

#[derive(Component)]
struct TuileLointaine;

#[derive(Component)]
struct MerLointaine;

#[derive(Resource)]
struct Lointain {
    tuiles: HashMap<(i32, i32), (Entity, usize, Handle<crate::sol_detail::MatSol>, u64)>,
    /// Tuiles de l'ancien repère, gardées à l'écran jusqu'à être recouvertes
    /// (entité, centre est/nord à sa création).
    anciennes: Vec<(Entity, Vec2)>,
    /// Temps écoulé depuis le dernier changement de repère (s).
    depuis: f32,
    /// Tuiles en calcul dans un fil à part (finesse, résultat).
    taches: HashMap<(i32, i32), (usize, Task<(Mesh, Option<Image>)>, u64)>,
}

pub(crate) struct ReliefLointainPlugin;

impl Plugin for ReliefLointainPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, preparer).add_systems(Update, (charger_tuiles, suivre_mer).run_if(crate::generique::scene_3d));
    }
}

/// Le relief national est-il installé ? (sinon : ancien sol lointain plat)
pub(crate) fn actif() -> bool {
    crate::region::mnt_national().is_some()
}

fn preparer(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut eaux: ResMut<Assets<crate::eau::MatEau>>) {
    if !actif() {
        return;
    }
    commands.insert_resource(Lointain { tuiles: HashMap::new(), anciennes: Vec::new(), depuis: 0.0, taches: HashMap::new() });
    // Mer : grand plan au niveau 0 qui suit la caméra.
    let mut eau = crate::eau::materiau_eau();
    eau.base.base_color = Color::srgb(0.10, 0.20, 0.24);
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(300_000.0, 300_000.0))),
        MeshMaterial3d(eaux.add(eau)),
        Transform::from_xyz(0.0, -0.3, 0.0),
        NotShadowCaster,
        MerLointaine,
        Name::new("Mer"),
    ));
}

fn suivre_mer(cams: Query<&GlobalTransform, With<ChaseCam>>, mut mer: Query<&mut Transform, With<MerLointaine>>) {
    let Ok(cam) = cams.get_single() else { return };
    let p = cam.translation();
    for mut t in &mut mer {
        t.translation.x = (p.x / 5_000.0).round() * 5_000.0;
        t.translation.z = (p.z / 5_000.0).round() * 5_000.0;
    }
}

/// La tuile (i, j) est-elle entièrement couverte par une zone de relief détaillé ?
fn sous_la_region(i: i32, j: i32, zones: &[[f32; 4]]) -> bool {
    let (e0, n0) = (i as f32 * TUILE, j as f32 * TUILE);
    let m = 3_200.0; // bande de raccord au bord de la zone
    zones.iter().any(|z| e0 >= z[0] + m && e0 + TUILE <= z[2] - m && n0 >= z[1] + m && n0 + TUILE <= z[3] - m)
}

/// Signature des zones détaillées qui touchent la tuile : si elle change, la
/// tuile est refaite (enfouie ou non).
fn signature(i: i32, j: i32, zones: &crate::villes::ZonesDetail) -> u64 {
    use std::hash::{Hash, Hasher};
    let (e0, n0) = (i as f32 * TUILE, j as f32 * TUILE);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (z, nom) in zones.liste.iter().zip(&zones.noms) {
        if e0 < z[2] && e0 + TUILE > z[0] && n0 < z[3] && n0 + TUILE > z[1] {
            nom.hash(&mut h);
        }
    }
    h.finish()
}

fn charger_tuiles(
    mut commands: Commands,
    lointain: Option<ResMut<Lointain>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut sols: ResMut<Assets<crate::sol_detail::MatSol>>,
    detail: Res<crate::sol_detail::Detail>,
    cams: Query<&GlobalTransform, With<ChaseCam>>,
    generation: Res<crate::monde::Generation>,
    mut vue: Local<crate::monde::Generation>,
    time: Res<Time<Real>>,
    poses_t: Query<&Transform, With<TuileLointaine>>,
    zones: Res<crate::villes::ZonesDetail>,
) {
    let z: Vec<[f32; 4]> = zones.liste.clone();
    let (Some(mut l), Ok(cam)) = (lointain, cams.get_single()) else { return };
    let l = &mut *l;
    let p = cam.translation();
    let (est, nord) = (p.x, -p.z);
    // Changement de repère : les tuiles restent à l'écran (décalées par
    // `monde::basculer`) et seront remplacées une à une.
    if *vue != *generation {
        *vue = *generation;
        l.depuis = 0.0;
        l.taches.clear();
        let motif = crate::sol_detail::motif();
        for ((i, j), (e, _, mat, _)) in l.tuiles.drain() {
            let c = Vec2::new((i as f32 + 0.5) * TUILE, (j as f32 + 0.5) * TUILE);
            l.anciennes.push((e, c));
            // Près de l'avion, le motif de canopée doit rester attaché au sol.
            let d = poses_t.get(e).map_or(f32::MAX, |t| (c + Vec2::new(t.translation.x, -t.translation.z)).distance(Vec2::new(est, nord)));
            if d < 18_000.0 {
                if let Some(m) = sols.get_mut(&mat) {
                    m.extension.params.z = motif.x;
                    m.extension.params.w = motif.y;
                }
            }
        }
    }
    l.depuis += time.delta_secs();
    if !l.anciennes.is_empty() {
        let (tuiles, depuis) = (&l.tuiles, l.depuis);
        let couvert = |q: Vec2| {
            let (i, j) = ((q.x / TUILE).floor() as i32, (q.y / TUILE).floor() as i32);
            tuiles.contains_key(&(i, j)) || (depuis > 8.0 && sous_la_region(i, j, &z))
        };
        let ici = Vec2::new(est, nord);
        l.anciennes.retain(|&(e, c)| {
            let Ok(t) = poses_t.get(e) else { return false };
            let m = c + Vec2::new(t.translation.x, -t.translation.z);
            let k = TUILE * 0.45;
            let recouverte = [m, m + Vec2::new(k, k), m + Vec2::new(-k, k), m + Vec2::new(k, -k), m + Vec2::new(-k, -k)].into_iter().all(couvert);
            if recouverte || depuis > 25.0 || m.distance(ici) > RAYON + TUILE * 1.5 {
                commands.entity(e).despawn_recursive();
                false
            } else {
                true
            }
        });
    }
    // Retrait des tuiles trop loin.
    let loin = RAYON + TUILE * 1.5;
    l.tuiles.retain(|&(i, j), (e, _, _, _)| {
        let c = Vec2::new((i as f32 + 0.5) * TUILE, (j as f32 + 0.5) * TUILE);
        // (une ville voisine prête la recouvre maintenant : inutile)
        let garde = c.distance(Vec2::new(est, nord)) < loin && !sous_la_region(i, j, &z);
        if !garde {
            commands.entity(*e).despawn_recursive();
        }
        garde
    });
    // Ajout (ou changement de finesse) des plus proches d'abord.
    let r = (RAYON / TUILE).ceil() as i32 + 1;
    let (ci, cj) = ((est / TUILE).floor() as i32, (nord / TUILE).floor() as i32);
    let mut a_faire: Vec<(f32, i32, i32, usize)> = Vec::new();
    for j in cj - r..=cj + r {
        for i in ci - r..=ci + r {
            if sous_la_region(i, j, &z) {
                continue;
            }
            let c = Vec2::new((i as f32 + 0.5) * TUILE, (j as f32 + 0.5) * TUILE);
            let d = c.distance(Vec2::new(est, nord));
            let actuelle = l.tuiles.get(&(i, j)).map(|x| x.1);
            let sig = signature(i, j, &zones);
            let a_jour = l.tuiles.get(&(i, j)).is_none_or(|x| x.3 == sig);
            if actuelle.is_none() && d >= RAYON + TUILE * 0.7 {
                continue;
            }
            let voulue = match actuelle {
                Some(MAILLES_FIN) if d < LARGE_AU_DELA => MAILLES_FIN,
                _ if d < FIN_SOUS => MAILLES_FIN,
                _ => MAILLES_LOIN,
            };
            if actuelle != Some(voulue) || !a_jour {
                a_faire.push((d, i, j, voulue));
            }
        }
    }
    a_faire.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Calcul (relief + image) dans des fils à part : le vol ne saccade pas.
    let pool = AsyncComputeTaskPool::get();
    for &(_, i, j, mailles) in &a_faire {
        if l.taches.len() >= 8 {
            break;
        }
        let sig = signature(i, j, &zones);
        if l.taches.get(&(i, j)).map(|t| (t.0, t.2)) == Some((mailles, sig)) {
            continue;
        }
        let px = if mailles == MAILLES_FIN { 512 } else { 96 };
        let zt = z.clone();
        let t = pool.spawn(async move {
            let image = crate::sol_national::image_tuile(i as f32 * TUILE, j as f32 * TUILE, TUILE, px);
            (maillage_tuile(i, j, mailles, image.is_some(), &zt), image)
        });
        l.taches.insert((i, j), (mailles, t, sig));
    }
    // Tuiles prêtes (quelques-unes par image : envoi au GPU).
    let cles: Vec<(i32, i32)> = l.taches.keys().copied().collect();
    let mut poses = 0;
    for k in cles {
        if poses >= PAR_IMAGE {
            break;
        }
        let Some((mailles, t, sig)) = l.taches.get_mut(&k) else { continue };
        let (mailles, sig) = (*mailles, *sig);
        let Some((m, image)) = block_on(future::poll_once(t)) else { continue };
        l.taches.remove(&k);
        poses += 1;
        let mat = sols.add(detail.sol_nature(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: image.map(|x| images.add(x)),
            perceptual_roughness: 1.0,
            reflectance: 0.2,
            cull_mode: None,
            ..default()
        }));
        let e = commands
            .spawn((crate::monde::Regional, crate::monde::PaysageConserve, Mesh3d(meshes.add(m)), MeshMaterial3d(mat.clone()), Transform::default(), NotShadowCaster, TuileLointaine, Name::new("Relief lointain")))
            .id();
        if let Some((ancienne, _, _, _)) = l.tuiles.insert(k, (e, mailles, mat, sig)) {
            commands.entity(ancienne).despawn_recursive();
        }
    }
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    crate::world::smoothstep(e0, e1, x)
}

/// Couleur du sol (linéaire) : forêt ou savane selon la latitude, le relief et
/// un bruit à grande échelle (massifs forestiers, clairières).
pub(crate) fn couleur_sol(north: f32, east: f32, h: f32) -> [f32; 4] {
    let (lat, lon) = crate::region::local_to_geo(north, east);
    // Le paysage se lit dans le relief alentour (sur ~1 km) : massifs et versants
    // boisés (Mayombe, Chaillu), forêts-galeries au fond des vallées, hauts
    // plateaux herbeux (Batéké), forêt sombre de la cuvette, basse et plate.
    let autour = |dn: f32, de: f32| crate::region::relief_national(north + dn, east + de).unwrap_or(h);
    let v = [autour(900.0, 0.0), autour(-900.0, 0.0), autour(0.0, 900.0), autour(0.0, -900.0)];
    let (bas, haut) = v.iter().fold((h, h), |(a, b), x| (a.min(*x), b.max(*x)));
    let rugosite = haut - bas;
    let moyenne = v.iter().sum::<f32>() / 4.0;
    let vallee = smooth(2.0, 25.0, moyenne - h);
    let massif = smooth(25.0, 110.0, rugosite);
    let plateau = smooth(520.0, 620.0, h) * (1.0 - smooth(10.0, 28.0, rugosite));
    let cuvette = (1.0 - smooth(365.0, 410.0, h)) * (1.0 - smooth(8.0, 20.0, rugosite)) * smooth(-3.0, -2.2, lat as f32);
    // Nord du pays : forêt dense ; sud : mosaïque forêt-savane.
    let foret_lat = smooth(-4.5, -0.5, lat as f32) * 0.5 + 0.2;
    let n = crate::decor::fbm((lon as f32 * 7.0).rem_euclid(1.0), (lat as f32 * 7.0).rem_euclid(1.0), 3, 4, 41);
    let f = (foret_lat + (n - 0.5) * 0.6 + massif * 0.65 + vallee * 0.4 + cuvette * 0.6 - plateau * 0.6).clamp(0.0, 1.0);
    let savane = [0.30, 0.26, 0.12];
    let foret = [0.05, 0.11, 0.035];
    let sable = [0.45, 0.40, 0.28];
    let mut c = [0.0; 3];
    for k in 0..3 {
        c[k] = savane[k] + (foret[k] - savane[k]) * f;
    }
    // Rivage : sable.
    if h < 4.0 {
        let t = 1.0 - smooth(0.5, 4.0, h);
        for k in 0..3 {
            c[k] += (sable[k] - c[k]) * t;
        }
    }
    [c[0], c[1], c[2], 1.0]
}

fn maillage_tuile(i: i32, j: i32, mailles: usize, avec_image: bool, zones: &[[f32; 4]]) -> Mesh {
    let n = mailles + 1;
    let pas = TUILE / mailles as f32;
    let (e0, n0) = (i as f32 * TUILE, j as f32 * TUILE);
    // Tuile qui chevauche une zone détaillée : un peu plus bas, cachée sous elle.
    let chevauche = zones.iter().any(|z| e0 < z[2] && e0 + TUILE > z[0] && n0 < z[3] && n0 + TUILE > z[1]);
    let abaisse = if chevauche { 4.0 } else { 0.0 };
    let mut h = vec![0.0f32; (n + 2) * (n + 2)];
    // Hauteurs avec une maille de marge pour les normales.
    for jj in 0..n + 2 {
        for ii in 0..n + 2 {
            let (e, no) = (e0 + (ii as f32 - 1.0) * pas, n0 + (jj as f32 - 1.0) * pas);
            h[jj * (n + 2) + ii] = crate::world::terrain_height(no, e);
        }
    }
    let hh = |ii: usize, jj: usize| h[jj * (n + 2) + ii];
    let mut pos = Vec::with_capacity(n * n);
    let mut nor = Vec::with_capacity(n * n);
    let mut col = Vec::with_capacity(n * n);
    let mut uv: Vec<[f32; 2]> = Vec::with_capacity(n * n);
    for jj in 0..n {
        for ii in 0..n {
            let (e, no) = (e0 + ii as f32 * pas, n0 + jj as f32 * pas);
            let y = hh(ii + 1, jj + 1);
            // Dans la zone détaillée (hors de sa bande de raccord), la tuile est
            // enfouie : le relief détaillé (procédural à Brazzaville) peut être
            // plus bas que le relief national et ne doit pas être percé.
            let bord = zones.iter().map(|z| (e - z[0]).min(z[2] - e).min(no - z[1]).min(z[3] - no)).fold(f32::MIN, f32::max);
            let enfoui = if bord > 3_200.0 { 300.0 } else { abaisse };
            pos.push([e, y - enfoui, -no]);
            let dx = (hh(ii + 2, jj + 1) - hh(ii, jj + 1)) / (2.0 * pas);
            let dz = (hh(ii + 1, jj + 2) - hh(ii + 1, jj)) / (2.0 * pas);
            // Repère Bevy : x = est, z = −nord.
            let normale = Vec3::new(-dx, 1.0, dz).normalize();
            nor.push(normale.to_array());
            // Estompage : versants et vallées lisibles même sous un soleil haut.
            // (appuyé : à cette échelle les pentes paraissent douces)
            let k = crate::world::estompage(normale).powf(1.6);
            // Avec l'image satellite, le sommet ne porte que l'estompage (plus léger).
            if avec_image {
                let k = crate::world::estompage(normale);
                col.push([k, k, k, 1.0]);
            } else {
                let c = couleur_sol(no, e, y);
                col.push([c[0] * k, c[1] * k, c[2] * k, 1.0]);
            }
            uv.push([ii as f32 / mailles as f32, 1.0 - jj as f32 / mailles as f32]);
        }
    }
    let mut idx = Vec::with_capacity(mailles * mailles * 6 + mailles * 24);
    for jj in 0..mailles {
        for ii in 0..mailles {
            let a = (jj * n + ii) as u32;
            let (b, c, d) = (a + 1, a + n as u32, a + n as u32 + 1);
            idx.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    // Jupe : le pourtour redescend, pour cacher l'écart avec une tuile voisine
    // d'une autre finesse.
    let tour: Vec<usize> = (0..n)
        .map(|k| k)
        .chain((1..n).map(|k| k * n + n - 1))
        .chain((0..n - 1).rev().map(|k| (n - 1) * n + k))
        .chain((1..n - 1).rev().map(|k| k * n))
        .collect();
    let base = pos.len() as u32;
    for &v in &tour {
        let p: [f32; 3] = pos[v];
        pos.push([p[0], p[1] - JUPE, p[2]]);
        nor.push(nor[v]);
        col.push(col[v]);
        uv.push(uv[v]);
    }
    for k in 0..tour.len() {
        let suivant = (k + 1) % tour.len();
        let (a, b) = (tour[k] as u32, tour[suivant] as u32);
        let (c, d) = (base + k as u32, base + suivant as u32);
        idx.extend_from_slice(&[a, c, b, b, c, d]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}
