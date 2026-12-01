//! Sol et toits en imagerie haute définition, par chunk.
//!
//! Source actuelle : mosaïque Maxar 2019 (OpenAerialMap, **CC BY-NC 4.0 → dev
//! seulement**), découpée par `tools/maxar_hd.py` en images de 2048 px par
//! chunk de 3 km dans `assets/dev-only/regions/<id>/hd/<cx>_<cy>.jpg`. Si le
//! dossier est absent (build distribué), rien ne change : sol Sentinel-2.
//! Une imagerie sous licence commerciale prendra la même place.
//!
//! - Sol : un maillage drapé sur le relief (+0,25 m, et au-dessus du niveau du
//!   fleuve) par chunk proche, texturé par l'image ; il recouvre les rubans de
//!   routes OSM et le plan d'eau (l'image montre les vraies routes et la vraie eau).
//! - Toits : les faces de toit des chunks OSM ont des UV planes dans le repère
//!   du chunk (script Blender) ; leur matériau est remplacé par l'image, ce qui
//!   leur donne leurs vraies couleurs vues d'en haut.
//! - Chargement : décodage JPEG + mipmaps dans une tâche de fond (pas d'à-coup).

use std::collections::HashMap;
use std::path::PathBuf;

use bevy::gltf::GltfMaterialName;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task};

use crate::camera::ChaseCam;
use crate::carte::{Carte, ChunkOsm};
use crate::world::{terrain_height, terrain_mesh_height};

/// Distance (m) jusqu'à laquelle un chunk reçoit son imagerie HD.
const DIST_HD: f32 = 4500.0;
/// Pas du maillage drapé (m).
const PAS: f32 = 40.0;
/// Marge (m) de l'image autour du chunk (= tools/maxar_hd.py, osm_vers_glb.py) :
/// les toits des bâtiments à cheval sur la limite restent dans l'image.
pub(crate) const MARGE: f32 = 96.0;

/// Couche fine : sous-tuiles de 1 km (3 × 3 par chunk, ≈ 0,5 m/pixel) posées
/// juste au-dessus de la couche du chunk, à moins de `DIST_FIN` m.
const DIST_FIN: f32 = 1000.0;
const SOUS: i32 = 3;
/// Marge (m) des sous-tuiles fines (= tools/maxar_hd.py, osm_vers_glb.py).
const MARGE_FIN: f32 = 30.0;

type CleFine = (i32, i32, i32, i32);

fn chemin_fin(region: &str, k: CleFine) -> PathBuf {
    crate::fleet::asset_root().join(format!("dev-only/regions/{region}/hd_fin/{}_{}_{}_{}.jpg", k.0, k.1, k.2, k.3))
}

fn chemin(region: &str, cx: i32, cy: i32) -> PathBuf {
    crate::fleet::asset_root().join(format!("dev-only/regions/{region}/hd/{cx}_{cy}.jpg"))
}

/// Imagerie HD chargée (ou en cours) par chunk.
#[derive(Resource, Default)]
pub(crate) struct HdSol {
    taches: HashMap<(i32, i32), Task<Option<Image>>>,
    materiaux: HashMap<(i32, i32), Handle<StandardMaterial>>,
    sols: HashMap<(i32, i32), Entity>,
    absents: std::collections::HashSet<(i32, i32)>,
    fin_taches: HashMap<CleFine, Task<Option<Image>>>,
    fin_sols: HashMap<CleFine, Entity>,
    /// Matériau des toits pour chaque sous-tuile fine chargée (UV 1).
    fin_toits: HashMap<CleFine, Handle<StandardMaterial>>,
    fin_absents: std::collections::HashSet<CleFine>,
}

#[derive(Component)]
pub(crate) struct SolHd;

/// Maillage de chunk déjà classé : toit (avec son chunk et sa sous-tuile) ou non.
#[derive(Component)]
pub(crate) enum ToitHd {
    Non,
    Oui { chunk: (i32, i32), sous: Option<(i32, i32)> },
}

/// Décode le JPEG et calcule ses mipmaps (dans une tâche de fond).
fn charger(path: PathBuf) -> Option<Image> {
    use bevy::image::{CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType};
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let bytes = std::fs::read(&path).ok()?;
    let img = Image::from_buffer(
        &bytes,
        ImageType::Extension("jpg"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::RENDER_WORLD,
    )
    .ok()?
    .convert(TextureFormat::Rgba8UnormSrgb)?;
    let (w, h) = (img.width(), img.height());
    let (data, levels) = crate::decor::mip_chain(&img.data, w, h);
    let mut out = Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data[..(w * h * 4) as usize].to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    out.data = data;
    out.texture_descriptor.mip_level_count = levels;
    out.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    Some(out)
}

/// Maillage drapé sur le relief couvrant le chunk (UV : Nord en haut).
pub(crate) fn maillage_sol(cx: i32, cy: i32, t: f32) -> Mesh {
    maillage_rect(cx as f32 * t, cy as f32 * t, t, PAS, MARGE, 0.6)
}

/// Hauteur (m) de la couche HD fine au-dessus du relief : plus basse sur
/// l'aérodrome pour que roues, feux de piste et PAPI restent au-dessus.
pub(crate) fn dessus_hd(north: f32, east: f32) -> f32 {
    if crate::aerodrome::airfield_distance(north, east) <= 0.0 { 0.14 } else { 0.7 }
}

/// Altitude d'un sommet du sol photo : relief affiché + `dessus` (sur
/// l'aérodrome, la photo est plaquée presque au sol : +12/14 cm).
fn noeud_photo(north: f32, east: f32, dessus: f32) -> f32 {
    let sur_aerodrome = crate::aerodrome::airfield_distance(north, east) <= 0.0;
    let d = match (sur_aerodrome, dessus > 0.65) {
        (true, true) => 0.14,  // couche fine
        (true, false) => 0.12, // couche du chunk
        _ => dessus,
    };
    terrain_mesh_height(north, east) + d
}

/// Altitude du sol photo drapé (`maillage_rect`) en (nord, est), interpolée sur
/// SES triangles (mêmes que le relief : (a, b, c) puis (b, d, c)).
fn hauteur_drape(north: f32, east: f32, e0: f32, n0: f32, t: f32, pas: f32, dessus: f32) -> f32 {
    let n = (t / pas).round().max(1.0);
    let pas = t / n;
    let x = ((east - e0) / pas).clamp(0.0, n);
    let y = ((north - n0) / pas).clamp(0.0, n);
    let (i, j) = (x.floor().min(n - 1.0), y.floor().min(n - 1.0));
    let (fx, fy) = (x - i, y - j);
    let node = |di: f32, dj: f32| noeud_photo(n0 + (j + dj) * pas, e0 + (i + di) * pas, dessus);
    let (a, b, c, d) = (node(0.0, 0.0), node(1.0, 0.0), node(0.0, 1.0), node(1.0, 1.0));
    if fx + fy <= 1.0 {
        a + (b - a) * fx + (c - a) * fy
    } else {
        d + (c - d) * (1.0 - fx) + (b - d) * (1.0 - fy)
    }
}

impl HdSol {
    /// Altitude (m) du sol photo HD AFFICHÉ en (nord, est) — couche fine si elle
    /// est posée, sinon celle du chunk —, ou `None` sans photo (sol Sentinel).
    /// `t` : taille des chunks (m).
    pub(crate) fn hauteur_photo(&self, north: f32, east: f32, t: f32) -> Option<f32> {
        let (cx, cy) = ((east / t).floor() as i32, (north / t).floor() as i32);
        let c = t / SOUS as f32;
        let (e0, n0) = (cx as f32 * t, cy as f32 * t);
        let i = (((east - e0) / c).floor() as i32).clamp(0, SOUS - 1);
        let j = (((north - n0) / c).floor() as i32).clamp(0, SOUS - 1);
        if self.fin_sols.contains_key(&(cx, cy, i, j)) {
            return Some(hauteur_drape(north, east, e0 + i as f32 * c, n0 + j as f32 * c, c, 20.0, 0.7));
        }
        self.sols.contains_key(&(cx, cy)).then(|| hauteur_drape(north, east, e0, n0, t, PAS, 0.6))
    }
}

/// Maillage drapé sur le carré [e0, e0+t] × [n0, n0+t], image avec `marge` m
/// de bord, à `dessus` m au-dessus du relief affiché.
fn maillage_rect(e0: f32, n0: f32, t: f32, pas: f32, marge: f32, dessus: f32) -> Mesh {
    let n = (t / pas).round() as u32;
    let pas = t / n as f32;
    let mut pos = Vec::new();
    let mut nor = Vec::new();
    let mut uv = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            let (e, no) = (e0 + i as f32 * pas, n0 + j as f32 * pas);
            // Sur le lit du fleuve, la photo passe SOUS le plan d'eau animé (sinon
            // ses pixels sombres recouvrent le fleuve).
            // Sur le maillage AFFICHÉ du relief (+0,6 m) : ne le traverse jamais.
            pos.push([e, noeud_photo(no, e, dessus), -no]);
            let d = 2.0;
            let dh_de = (terrain_height(no, e + d) - terrain_height(no, e - d)) / (2.0 * d);
            let dh_dn = (terrain_height(no + d, e) - terrain_height(no - d, e)) / (2.0 * d);
            nor.push(Vec3::new(-dh_de, 1.0, dh_dn).normalize().to_array());
            let (u, v) = (i as f32 * pas, j as f32 * pas);
            uv.push([(u + marge) / (t + 2.0 * marge), 1.0 - (v + marge) / (t + 2.0 * marge)]);
        }
    }
    let w = n + 1;
    let mut idx = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let a = j * w + i;
            idx.extend_from_slice(&[a, a + 1, a + w, a + 1, a + w + 1, a + w]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

/// Lance / termine les chargements et pose ou retire les sols HD.
#[allow(clippy::too_many_arguments)]
pub(crate) fn maj_hd(
    mut commands: Commands,
    carte: Res<Carte>,
    mut hd: ResMut<HdSol>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sols: ResMut<Assets<crate::sol_detail::MatSol>>,
    detail: Res<crate::sol_detail::Detail>,
    cam: Query<&GlobalTransform, With<ChaseCam>>,
) {
    let Ok(cam) = cam.get_single() else { return };
    let p = cam.translation();
    let (est, nord) = (p.x, -p.z);
    let t = carte.region.taille_chunk_m;
    let region = carte.region.id.clone();

    // Chunks voulus : ceux qui ont un chunk OSM et sont à moins de DIST_HD.
    let mut voulus = Vec::new();
    for &(cx, cy) in carte.chunks.keys() {
        let (e0, n0) = (cx as f32 * t, cy as f32 * t);
        let dx = (e0 - est).max(est - (e0 + t)).max(0.0);
        let dy = (n0 - nord).max(nord - (n0 + t)).max(0.0);
        if (dx * dx + dy * dy).sqrt() < DIST_HD && carte.chunk_debloque(cx, cy) {
            voulus.push((cx, cy));
        }
    }
    let pool = AsyncComputeTaskPool::get();
    for &k in &voulus {
        if hd.materiaux.contains_key(&k) || hd.taches.contains_key(&k) || hd.absents.contains(&k) {
            continue;
        }
        let path = chemin(&region, k.0, k.1);
        if !path.is_file() {
            hd.absents.insert(k);
            continue;
        }
        hd.taches.insert(k, pool.spawn(async move { charger(path) }));
    }
    // Chargements terminés → matériau + sol drapé.
    let prets: Vec<_> = hd.taches.keys().copied().collect();
    for k in prets {
        let Some(task) = hd.taches.get_mut(&k) else { continue };
        let Some(res) = block_on(future::poll_once(task)) else { continue };
        hd.taches.remove(&k);
        let Some(img) = res else {
            hd.absents.insert(k);
            continue;
        };
        let mat = materials.add(StandardMaterial {
            base_color_texture: Some(images.add(img)),
            perceptual_roughness: 0.92,
            reflectance: 0.2,
            ..default()
        });
        // Le sol reçoit le détail ; `mat` (standard) reste pour les toits.
        // Chunk de ville (densité au centre) : les toits de la photo deviennent de la terre.
        let base = materials.get(&mat).cloned().unwrap_or_default();
        let (ce, cn) = ((k.0 as f32 + 0.5) * t, (k.1 as f32 + 0.5) * t);
        let sol = sols.add(if crate::region::urban_density(cn, ce) > 0.3 { detail.sol_ville(base) } else { detail.sol(base) });
        let e = commands
            .spawn((crate::monde::Regional, Mesh3d(meshes.add(maillage_sol(k.0, k.1, t))), MeshMaterial3d(sol), SolHd, NotShadowCaster))
            .id();
        hd.materiaux.insert(k, mat);
        hd.sols.insert(k, e);
    }
    // --- Couche fine autour de la caméra. ---
    let c = t / SOUS as f32;
    let mut fins = Vec::new();
    for &(cx, cy) in &voulus {
        for i in 0..SOUS {
            for j in 0..SOUS {
                let (e0, n0) = (cx as f32 * t + i as f32 * c, cy as f32 * t + j as f32 * c);
                let dx = (e0 - est).max(est - (e0 + c)).max(0.0);
                let dy = (n0 - nord).max(nord - (n0 + c)).max(0.0);
                if (dx * dx + dy * dy).sqrt() < DIST_FIN {
                    fins.push((cx, cy, i, j));
                }
            }
        }
    }
    for &k in &fins {
        if hd.fin_sols.contains_key(&k) || hd.fin_taches.contains_key(&k) || hd.fin_absents.contains(&k) {
            continue;
        }
        let path = chemin_fin(&region, k);
        if !path.is_file() {
            hd.fin_absents.insert(k);
            continue;
        }
        hd.fin_taches.insert(k, pool.spawn(async move { charger(path) }));
    }
    let prets: Vec<_> = hd.fin_taches.keys().copied().collect();
    for k in prets {
        let Some(task) = hd.fin_taches.get_mut(&k) else { continue };
        let Some(res) = block_on(future::poll_once(task)) else { continue };
        hd.fin_taches.remove(&k);
        let Some(img) = res else {
            hd.fin_absents.insert(k);
            continue;
        };
        let image = images.add(img);
        let mat = sols.add(detail.sol_ville(StandardMaterial {
            base_color_texture: Some(image.clone()),
            perceptual_roughness: 0.92,
            reflectance: 0.2,
            ..default()
        }));
        // Même image pour les toits, lue avec leur 2e jeu d'UV (cadrage sous-tuile).
        let toits = materials.add(StandardMaterial {
            base_color_texture: Some(image),
            base_color_channel: bevy::pbr::UvChannel::Uv1,
            perceptual_roughness: 0.6,
            reflectance: 0.3,
            ..default()
        });
        let (e0, n0) = (k.0 as f32 * t + k.2 as f32 * c, k.1 as f32 * t + k.3 as f32 * c);
        let e = commands
            .spawn((crate::monde::Regional, Mesh3d(meshes.add(maillage_rect(e0, n0, c, 20.0, MARGE_FIN, 0.7))), MeshMaterial3d(mat), SolHd, NotShadowCaster))
            .id();
        hd.fin_sols.insert(k, e);
        hd.fin_toits.insert(k, toits);
    }
    let loin: Vec<_> = hd.fin_sols.keys().filter(|k| !fins.contains(k)).copied().collect();
    for k in loin {
        if let Some(e) = hd.fin_sols.remove(&k) {
            commands.entity(e).despawn_recursive();
        }
        hd.fin_toits.remove(&k);
    }

    // Trop loin : on libère (les toits gardent leur matériau jusqu'au rechargement du chunk).
    let loin: Vec<_> = hd.materiaux.keys().filter(|k| !voulus.contains(k)).copied().collect();
    for k in loin {
        hd.materiaux.remove(&k);
        if let Some(e) = hd.sols.remove(&k) {
            commands.entity(e).despawn_recursive();
        }
    }
}

/// Classe une fois chaque maillage de chunk OSM : toit (matériau « toit_… » ou
/// « dalle_… », suffixe « @i_j » = sous-tuile fine) ou non.
pub(crate) fn classer_toits(
    mut commands: Commands,
    q: Query<(Entity, &GltfMaterialName), Without<ToitHd>>,
    parents: Query<&Parent>,
    chunks: Query<&ChunkOsm>,
) {
    for (e, nom) in &q {
        let (base, suffixe) = nom.0.split_once('@').map_or((nom.0.as_str(), None), |(b, s)| (b, Some(s)));
        let toit = base.starts_with("toit_") || base.starts_with("dalle_");
        let mut cur = e;
        let mut chunk = None;
        for _ in 0..8 {
            if let Ok(c) = chunks.get(cur) {
                chunk = Some((c.0, c.1));
                break;
            }
            match parents.get(cur) {
                Ok(p) => cur = p.get(),
                Err(_) => break,
            }
        }
        let classe = match (toit, chunk) {
            (true, Some(chunk)) => ToitHd::Oui { chunk, sous: suffixe.and_then(sous_tuile) },
            _ => ToitHd::Non,
        };
        commands.entity(e).insert(classe);
    }
}

/// « i_j » → (i, j).
fn sous_tuile(s: &str) -> Option<(i32, i32)> {
    let (i, j) = s.split_once('_')?;
    Some((i.parse().ok()?, j.parse().ok()?))
}

/// Toits : image fine de leur sous-tuile si elle est chargée, sinon image du
/// chunk ; sans imagerie, ils gardent leur couleur.
pub(crate) fn toits_hd(hd: Res<HdSol>, mut q: Query<(&ToitHd, &mut MeshMaterial3d<StandardMaterial>)>) {
    for (t, mut mat) in &mut q {
        let ToitHd::Oui { chunk, sous } = t else { continue };
        let voulu = sous
            .and_then(|(i, j)| hd.fin_toits.get(&(chunk.0, chunk.1, i, j)))
            .or_else(|| hd.materiaux.get(chunk));
        if let Some(m) = voulu {
            if mat.0 != *m {
                mat.0 = m.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sol_drape_couvre_le_chunk_nord_en_haut() {
        let m = maillage_sol(1, -1, 3000.0);
        let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let Some(bevy::render::mesh::VertexAttributeValues::Float32x2(uv)) = m.attribute(Mesh::ATTRIBUTE_UV_0) else { panic!() };
        // Premier sommet : coin Sud-Ouest (est 3000, nord −3000) → bas de l'image (v = 1).
        assert_eq!((p[0][0], -p[0][2]), (3000.0, -3000.0));
        let m = MARGE / (3000.0 + 2.0 * MARGE);
        assert!((uv[0][0] - m).abs() < 1e-6 && (uv[0][1] - (1.0 - m)).abs() < 1e-6);
        // Dernier : coin Nord-Est → haut droite de l'image (v = 0).
        let l = p.len() - 1;
        assert_eq!((p[l][0], -p[l][2]), (6000.0, 0.0));
        assert!((uv[l][0] - (1.0 - m)).abs() < 1e-6 && (uv[l][1] - m).abs() < 1e-6);
    }
}

#[cfg(test)]
mod tests_toits {
    use super::*;

    #[test]
    fn suffixe_de_sous_tuile() {
        assert_eq!(sous_tuile("2_0"), Some((2, 0)));
        assert_eq!(sous_tuile("x"), None);
    }
}
