//! Arbres réels détectés sur l'imagerie (`tools/arbres_hd.py`, dev-only) :
//! un arbre 3D (tronc + houppier) à l'emplacement de chaque houppier vu du
//! ciel, de la taille mesurée sur la photo. Les arbres d'un chunk sont
//! d'une cellule de 250 m sont fusionnés en UN maillage (construit en tâche
//! de fond), chargé à moins de `DIST` m de la caméra. Sans fichier (version distribuée), rien ne change.

use std::collections::{HashMap, HashSet};

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task};

use crate::camera::ChaseCam;
use crate::carte::Carte;
use crate::world::terrain_mesh_height;

const DIST: f32 = 1200.0;
/// Cellules de 250 m (12 × 12 par chunk de 3 km) : on ne charge que les arbres
/// proches, et la même grille que les maisons (maisons.rs).
const SOUS: i32 = 12;
/// Rayon (m) où les arbres deviennent des modèles 3D (manguiers, palmiers).
const RAYON_MODELES: f32 = 300.0;
/// Distances (m) de passage détaillé → moyen → léger (arbres).
const PALIERS_ARBRES: [f32; 2] = [45.0, 130.0];
/// Au-dessus de cette hauteur sol (m), seulement les formes simples.
const PLAFOND_MODELES: f32 = 350.0;

type Cle = (i32, i32, i32, i32);

#[derive(Resource, Default)]
pub(crate) struct Arbres {
    taches: HashMap<Cle, Task<Option<(Mesh, Vec<[f32; 3]>)>>>,
    charges: HashMap<Cle, Entity>,
    /// Arbres (est, nord, rayon) de chaque cellule chargée.
    listes: HashMap<Cle, Vec<[f32; 3]>>,
    /// Modèles posés dans les cellules proches (leur forme simple est masquée).
    modeles: HashMap<Cle, Vec<Entity>>,
    absents: HashSet<Cle>,
    materiau: Option<Handle<StandardMaterial>>,
}

fn hash(x: f32, y: f32) -> f32 {
    let mut h = (x.to_bits()).wrapping_mul(374_761_393) ^ (y.to_bits()).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Maillage fusionné des arbres listés (est, nord, rayon) : tronc (prisme à
/// 3 pans) et houppier (dôme à 5 pans, aplati), couleurs par sommet.
pub(crate) fn maillage_arbres(arbres: &[[f32; 3]]) -> Mesh {
    let mut pos = Vec::with_capacity(arbres.len() * 20);
    let mut nor = Vec::with_capacity(arbres.len() * 20);
    let mut col = Vec::with_capacity(arbres.len() * 20);
    let mut idx: Vec<u32> = Vec::with_capacity(arbres.len() * 54);
    let tronc = [0.06, 0.035, 0.02, 1.0]; // linéaire
    for &[e, n, r] in arbres {
        if crate::aerodrome::airfield_distance(n, e) <= 0.0 || crate::region::shore_distance(n, e) < 2.0 {
            continue;
        }
        let sol = terrain_mesh_height(n, e) + crate::hd::dessus_hd(n, e);
        let v = hash(e, n);
        let h = (r * 2.3).clamp(3.5, 20.0) * (0.85 + 0.3 * v);
        let (rh, rv) = (r * (0.95 + 0.2 * v), r * (0.55 + 0.25 * v));
        let ft = (h - rv * 1.6).max(1.2); // hauteur du tronc
        let base = Vec3::new(e, sol, -n);
        // Tronc.
        let rt = (r * 0.09).clamp(0.12, 0.5);
        let i0 = pos.len() as u32;
        for k in 0..3 {
            let a = k as f32 * std::f32::consts::TAU / 3.0;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            pos.push((base + d * rt).to_array());
            pos.push((base + d * rt + Vec3::Y * (ft + rv * 0.5)).to_array());
            nor.push(d.to_array());
            nor.push(d.to_array());
            col.push(tronc);
            col.push(tronc);
        }
        for k in 0..3u32 {
            let (a, b) = (i0 + 2 * k, i0 + 2 * ((k + 1) % 3));
            idx.extend_from_slice(&[a, a + 1, b, b, a + 1, b + 1]);
        }
        // Houppier : anneau de 6 sommets + sommet haut + sommet bas.
        let c = base + Vec3::Y * (ft + rv);
        // Couleurs de sommet en valeurs LINÉAIRES (≈ sRGB 0,14 / 0,26 / 0,10 : vert sombre des manguiers).
        let vert = [0.015 + 0.012 * v, 0.045 + 0.03 * v, 0.010 + 0.008 * v, 1.0];
        let sombre = [vert[0] * 0.6, vert[1] * 0.6, vert[2] * 0.6, 1.0];
        let j0 = pos.len() as u32;
        let rot = v * 6.28;
        for k in 0..5 {
            let a = rot + k as f32 * std::f32::consts::TAU / 5.0;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let rr = rh * (0.85 + 0.3 * hash(e + k as f32, n));
            pos.push((c + d * rr).to_array());
            nor.push(d.to_array());
            col.push(vert);
        }
        pos.push((c + Vec3::Y * rv).to_array());
        nor.push([0.0, 1.0, 0.0]);
        col.push([vert[0] * 1.15, vert[1] * 1.15, vert[2] * 1.1, 1.0]);
        pos.push((c - Vec3::Y * rv * 0.8).to_array());
        nor.push([0.0, -1.0, 0.0]);
        col.push(sombre);
        let (haut, bas) = (j0 + 5, j0 + 6);
        for k in 0..5u32 {
            let (a, b) = (j0 + k, j0 + (k + 1) % 5);
            idx.extend_from_slice(&[a, haut, b, b, bas, a]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

fn lire(path: std::path::PathBuf) -> Option<Vec<[f32; 3]>> {
    let b = std::fs::read(path).ok()?;
    Some(
        b.chunks_exact(12)
            .map(|c| {
                let f = |o: usize| f32::from_le_bytes(c[o..o + 4].try_into().unwrap());
                [f(0), f(4), f(8)]
            })
            .collect(),
    )
}

pub(crate) fn maj_arbres(
    mut commands: Commands,
    carte: Res<Carte>,
    mut arbres: ResMut<Arbres>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    maisons: Res<crate::maisons::MaisonsVille>,
    cam: Query<&GlobalTransform, With<ChaseCam>>,
) {
    let Ok(cam) = cam.get_single() else { return };
    let p = cam.translation();
    let (est, nord) = (p.x, -p.z);
    let t = carte.region.taille_chunk_m;
    let region = carte.region.id.clone();
    let c = t / SOUS as f32;
    let mut voulus = Vec::new();
    for &(cx, cy) in carte.chunks.keys() {
        if !carte.chunk_debloque(cx, cy) {
            continue;
        }
        for i in 0..SOUS {
            for j in 0..SOUS {
                let (e0, n0) = (cx as f32 * t + i as f32 * c, cy as f32 * t + j as f32 * c);
                let dx = (e0 - est).max(est - (e0 + c)).max(0.0);
                let dy = (n0 - nord).max(nord - (n0 + c)).max(0.0);
                if (dx * dx + dy * dy).sqrt() < DIST {
                    voulus.push((cx, cy, i, j));
                }
            }
        }
    }
    let pool = AsyncComputeTaskPool::get();
    for &k in &voulus {
        if arbres.charges.contains_key(&k) || arbres.taches.contains_key(&k) || arbres.absents.contains(&k) {
            continue;
        }
        let path = crate::fleet::asset_root().join(format!("dev-only/regions/{region}/arbres/{}_{}.bin", k.0, k.1));
        if !path.is_file() {
            arbres.absents.insert(k);
            continue;
        }
        let (e0, n0) = (k.0 as f32 * t + k.2 as f32 * c, k.1 as f32 * t + k.3 as f32 * c);
        arbres.taches.insert(
            k,
            pool.spawn(async move {
                lire(path).map(|a| {
                    let dans: Vec<_> = a.into_iter().filter(|p| p[0] >= e0 && p[0] < e0 + c && p[1] >= n0 && p[1] < n0 + c).collect();
                    (maillage_arbres(&dans), dans)
                })
            }),
        );
    }
    let mat = arbres
        .materiau
        .get_or_insert_with(|| materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, reflectance: 0.15, ..default() }))
        .clone();
    let prets: Vec<_> = arbres.taches.keys().copied().collect();
    for k in prets {
        let Some(task) = arbres.taches.get_mut(&k) else { continue };
        let Some(res) = block_on(future::poll_once(task)) else { continue };
        arbres.taches.remove(&k);
        match res {
            Some((m, liste)) => {
                let e = commands.spawn((crate::monde::Regional, Mesh3d(meshes.add(m)), MeshMaterial3d(mat.clone()), NotShadowCaster, Name::new("Arbres"), crate::collision::Solide::new("un arbre"))).id();
                arbres.charges.insert(k, e);
                arbres.listes.insert(k, liste);
            }
            None => {
                arbres.absents.insert(k);
            }
        }
    }
    let loin: Vec<_> = arbres.charges.keys().filter(|k| !voulus.contains(k)).copied().collect();
    for k in loin {
        if let Some(e) = arbres.charges.remove(&k) {
            commands.entity(e).despawn_recursive();
        }
        arbres.listes.remove(&k);
        for e in arbres.modeles.remove(&k).unwrap_or_default() {
            commands.entity(e).despawn();
        }
    }

    // Près de la caméra : manguiers et palmiers modélisés à la place des formes simples.
    let types = maisons.arbres.clone();
    if types.is_empty() {
        return;
    }
    let haut = p.y - terrain_mesh_height(nord, est);
    let cles: Vec<Cle> = arbres.charges.keys().copied().collect();
    for k in cles {
        let centre = Vec2::new(k.0 as f32 * t + (k.2 as f32 + 0.5) * c, k.1 as f32 * t + (k.3 as f32 + 0.5) * c);
        let pres = haut < PLAFOND_MODELES && centre.distance(Vec2::new(est, nord)) <= RAYON_MODELES;
        let forme = arbres.charges[&k];
        match (pres, arbres.modeles.contains_key(&k)) {
            (true, false) => {
                let liste = arbres.listes.get(&k).cloned().unwrap_or_default();
                let es = poser_arbres(&mut commands, &types, &liste);
                arbres.modeles.insert(k, es);
                commands.entity(forme).insert(Visibility::Hidden);
            }
            (false, true) => {
                for e in arbres.modeles.remove(&k).unwrap_or_default() {
                    commands.entity(e).despawn();
                }
                commands.entity(forme).insert(Visibility::Inherited);
            }
            _ => {}
        }
    }
}

/// Instances des arbres modélisés : palmier (types[1]) pour un arbre sur
/// quatre, sinon manguier (types[0]) ; hauteur comme la forme simple.
fn poser_arbres(commands: &mut Commands, types: &[crate::maisons::TypeMaison], liste: &[[f32; 3]]) -> Vec<Entity> {
    let mut es = Vec::with_capacity(liste.len() * 3);
    for &[e, n, r] in liste {
        if crate::aerodrome::airfield_distance(n, e) <= 0.0 || crate::region::shore_distance(n, e) < 2.0 {
            continue;
        }
        let v = hash(e, n);
        let ty = &types[if types.len() > 1 && hash(n, e) < 0.25 { 1 } else { 0 }];
        let h = (r * 2.3).clamp(3.5, 20.0) * (0.85 + 0.3 * v);
        let sol = terrain_mesh_height(n, e) + crate::hd::dessus_hd(n, e);
        let tr = Transform::from_xyz(e, sol, -n)
            .with_rotation(Quat::from_rotation_y(v * std::f32::consts::TAU))
            .with_scale(Vec3::splat(h / ty.dims.y.max(1e-3)));
        es.extend(crate::maisons::poser_niveaux(commands, ty, tr, PALIERS_ARBRES, false, None));
    }
    es
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_arbre_complet() {
        // Un arbre loin de l'aérodrome et du fleuve : 13 sommets, 16 triangles.
        let (n, e) = crate::region::geo_to_local(-4.2700, 15.2330);
        let m = maillage_arbres(&[[e, n, 4.0]]);
        assert_eq!(m.count_vertices(), 13);
        assert_eq!(m.indices().unwrap().len(), 16 * 3);
        // Sur l'aérodrome : pas d'arbre.
        assert_eq!(maillage_arbres(&[[0.0, 275.0, 4.0]]).count_vertices(), 0);
    }
}
