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

use crate::camera::ChaseCam;

/// Côté d'une tuile (m) et nombre de mailles par côté.
const TUILE: f32 = 12_000.0;
const MAILLES: usize = 30;
/// Rayon de chargement (m).
const RAYON: f32 = 72_000.0;
/// Tuiles créées au plus par image (pas d'à-coup au démarrage).
const PAR_IMAGE: usize = 3;

#[derive(Component)]
struct TuileLointaine;

#[derive(Component)]
struct MerLointaine;

#[derive(Resource)]
struct Lointain {
    mat: Handle<StandardMaterial>,
    tuiles: HashMap<(i32, i32), Entity>,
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

fn preparer(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>, mut meshes: ResMut<Assets<Mesh>>, mut eaux: ResMut<Assets<crate::eau::MatEau>>) {
    if !actif() {
        return;
    }
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 1.0, ..default() });
    commands.insert_resource(Lointain { mat, tuiles: HashMap::new() });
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

/// La tuile (i, j) est-elle entièrement couverte par le relief détaillé de la région ?
fn sous_la_region(i: i32, j: i32) -> bool {
    let (e, n) = (crate::region::region_e(), crate::region::region_n());
    let (e0, n0) = (i as f32 * TUILE, j as f32 * TUILE);
    let m = 3_200.0; // bande de raccord au bord de la région
    e0 >= e[0] + m && e0 + TUILE <= e[1] - m && n0 >= n[0] + m && n0 + TUILE <= n[1] - m
}

fn charger_tuiles(
    mut commands: Commands,
    lointain: Option<ResMut<Lointain>>,
    mut meshes: ResMut<Assets<Mesh>>,
    cams: Query<&GlobalTransform, With<ChaseCam>>,
    generation: Res<crate::monde::Generation>,
    mut vue: Local<crate::monde::Generation>,
) {
    let (Some(mut l), Ok(cam)) = (lointain, cams.get_single()) else { return };
    // Bascule de région : tuiles retirées avec le décor régional, à refaire
    // dans le nouveau repère.
    if *vue != *generation {
        *vue = *generation;
        l.tuiles.clear();
    }
    let p = cam.translation();
    let (est, nord) = (p.x, -p.z);
    // Retrait des tuiles trop loin.
    let loin = RAYON + TUILE * 1.5;
    l.tuiles.retain(|&(i, j), e| {
        let c = Vec2::new((i as f32 + 0.5) * TUILE, (j as f32 + 0.5) * TUILE);
        let garde = c.distance(Vec2::new(est, nord)) < loin;
        if !garde {
            commands.entity(*e).despawn_recursive();
        }
        garde
    });
    // Ajout des plus proches d'abord.
    let r = (RAYON / TUILE).ceil() as i32 + 1;
    let (ci, cj) = ((est / TUILE).floor() as i32, (nord / TUILE).floor() as i32);
    let mut manquantes: Vec<(f32, i32, i32)> = Vec::new();
    for j in cj - r..=cj + r {
        for i in ci - r..=ci + r {
            if l.tuiles.contains_key(&(i, j)) || sous_la_region(i, j) {
                continue;
            }
            let c = Vec2::new((i as f32 + 0.5) * TUILE, (j as f32 + 0.5) * TUILE);
            let d = c.distance(Vec2::new(est, nord));
            if d < RAYON + TUILE * 0.7 {
                manquantes.push((d, i, j));
            }
        }
    }
    manquantes.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &(_, i, j) in manquantes.iter().take(PAR_IMAGE) {
        let mesh = meshes.add(maillage_tuile(i, j));
        let e = commands
            .spawn((crate::monde::Regional, Mesh3d(mesh), MeshMaterial3d(l.mat.clone()), Transform::default(), NotShadowCaster, TuileLointaine, Name::new("Relief lointain")))
            .id();
        l.tuiles.insert((i, j), e);
    }
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    crate::world::smoothstep(e0, e1, x)
}

/// Couleur du sol (linéaire) : forêt ou savane selon la latitude, le relief et
/// un bruit à grande échelle (massifs forestiers, clairières).
pub(crate) fn couleur_sol(north: f32, east: f32, h: f32) -> [f32; 4] {
    let (lat, lon) = crate::region::local_to_geo(north, east);
    // Nord du pays : forêt dense ; sud : mosaïque forêt-savane.
    let foret_lat = smooth(-4.5, -0.5, lat as f32) * 0.6 + 0.25;
    let n = crate::decor::fbm((lon as f32 * 7.0).rem_euclid(1.0), (lat as f32 * 7.0).rem_euclid(1.0), 3, 4, 41);
    // Vallées (sous le relief moyen alentour) : forêts-galeries.
    let vallee = 1.0 - smooth(0.0, 40.0, h - crate::region::relief_national(north + 1500.0, east).unwrap_or(h).min(crate::region::relief_national(north, east + 1500.0).unwrap_or(h)));
    let f = (foret_lat + (n - 0.5) * 0.9 + vallee * 0.25).clamp(0.0, 1.0);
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

fn maillage_tuile(i: i32, j: i32) -> Mesh {
    let n = MAILLES + 1;
    let pas = TUILE / MAILLES as f32;
    let (e0, n0) = (i as f32 * TUILE, j as f32 * TUILE);
    // Tuile qui chevauche la région détaillée : un peu plus bas, cachée sous elle.
    let (er, nr) = (crate::region::region_e(), crate::region::region_n());
    let chevauche = e0 < er[1] && e0 + TUILE > er[0] && n0 < nr[1] && n0 + TUILE > nr[0];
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
    for jj in 0..n {
        for ii in 0..n {
            let (e, no) = (e0 + ii as f32 * pas, n0 + jj as f32 * pas);
            let y = hh(ii + 1, jj + 1);
            // Dans la zone détaillée (hors de sa bande de raccord), la tuile est
            // enfouie : le relief détaillé (procédural à Brazzaville) peut être
            // plus bas que le relief national et ne doit pas être percé.
            let bord = (e - er[0]).min(er[1] - e).min(no - nr[0]).min(nr[1] - no);
            let enfoui = if bord > 3_200.0 { 300.0 } else { abaisse };
            pos.push([e, y - enfoui, -no]);
            let dx = (hh(ii + 2, jj + 1) - hh(ii, jj + 1)) / (2.0 * pas);
            let dz = (hh(ii + 1, jj + 2) - hh(ii + 1, jj)) / (2.0 * pas);
            // Repère Bevy : x = est, z = −nord.
            nor.push(Vec3::new(-dx, 1.0, dz).normalize().to_array());
            col.push(couleur_sol(no, e, y));
        }
    }
    let mut idx = Vec::with_capacity(MAILLES * MAILLES * 6);
    for jj in 0..MAILLES {
        for ii in 0..MAILLES {
            let a = (jj * n + ii) as u32;
            let (b, c, d) = (a + 1, a + n as u32, a + n as u32 + 1);
            idx.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}
