//! Matériaux PBR du cockpit : textures générées au démarrage (aucun fichier,
//! aucune licence) et posées sur les matériaux du modèle Blender par leur nom.
//!
//! - **Peinture** du tableau : « peau d'orange » fine + légères taches.
//! - **Cuir / vinyle** de l'auvent rembourré : grain en pastilles (cellulaire).
//! - **Plastique** des appareils et boutons : grain très fin.
//! - **Métal brossé** (chrome, vis, boutons métalliques) : stries + rayures
//!   qui changent la rugosité.
//! - **Moquette** du plancher, **tissu** du plafond.
//! - Habitacle (`cabine.glb`) : **cuir** des sièges, **garnissage** moulé des
//!   portes et parois, **caoutchouc** des pédales, **sangles** des ceintures.
//!
//! Le modèle Blender porte des UV en coordonnées monde (1 répétition = 25 cm,
//! `tools/blender/cockpit_c172.py`) et ses tangentes, d'où des cartes de
//! normales à la bonne échelle sur toutes les pièces.

use std::collections::HashSet;

use bevy::gltf::GltfMaterialName;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::cockpit::{CockpitRoot, Yoke};
use crate::decor::{fbm, hash, mip_chain};

const T: u32 = 512;

/// Textures partagées du cockpit.
#[derive(Resource)]
pub(crate) struct TexturesCockpit {
    n_peinture: Handle<Image>,
    n_cuir: Handle<Image>,
    n_plastique: Handle<Image>,
    n_brosse: Handle<Image>,
    pub(crate) n_moquette: Handle<Image>,
    pub(crate) n_tissu: Handle<Image>,
    /// Couleur : taches légères (multiplie la couleur de base).
    taches: Handle<Image>,
    /// Rugosité / métal (G / B) : variations douces.
    mr_doux: Handle<Image>,
    /// Rugosité / métal : rayures et usure (métaux).
    mr_rayures: Handle<Image>,
}

fn image(data: Vec<u8>, srgb: bool) -> Image {
    let (all, levels) = mip_chain(&data, T, T);
    let mut img = Image::new(
        Extent3d { width: T, height: T, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm },
        RenderAssetUsages::RENDER_WORLD,
    );
    img.data = all;
    img.texture_descriptor.mip_level_count = levels;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    img
}

/// Carte de normales (convention glTF) depuis un champ de hauteur raccordable.
/// `force` : pente donnée par une différence de hauteur de 1 entre deux pixels.
fn carte_normales(force: f32, h: impl Fn(f32, f32) -> f32) -> Image {
    let n = T as usize;
    let hs: Vec<f32> = (0..n * n).map(|i| h((i % n) as f32 / T as f32, (i / n) as f32 / T as f32)).collect();
    let at = |x: usize, y: usize| hs[(y % n) * n + (x % n)];
    let mut data = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let dx = (at(x + 1, y) - at(x + n - 1, y)) * 0.5 * force;
            let dy = (at(x, y + 1) - at(x, y + n - 1)) * 0.5 * force;
            let v = Vec3::new(-dx, dy, 1.0).normalize();
            data.extend_from_slice(&[
                ((v.x * 0.5 + 0.5) * 255.0) as u8,
                ((v.y * 0.5 + 0.5) * 255.0) as u8,
                ((v.z * 0.5 + 0.5) * 255.0) as u8,
                255,
            ]);
        }
    }
    image(data, false)
}

/// Image RGBA8 (une valeur par canal R, G, B dans [0, 1]).
fn carte(srgb: bool, f: impl Fn(f32, f32) -> [f32; 3]) -> Image {
    let mut data = Vec::with_capacity((T * T * 4) as usize);
    for y in 0..T {
        for x in 0..T {
            let c = f(x as f32 / T as f32, y as f32 / T as f32);
            for k in c {
                data.push((k.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
            data.push(255);
        }
    }
    image(data, srgb)
}

/// Bruit cellulaire raccordable : distance au germe le plus proche (période `p`).
pub(crate) fn cellules(u: f32, v: f32, p: i32, seed: u32) -> f32 {
    let (x, y) = (u * p as f32, v * p as f32);
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let mut d = f32::MAX;
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (xi + i, yi + j);
            let (wx, wy) = (cx.rem_euclid(p), cy.rem_euclid(p));
            let gx = cx as f32 + hash(wx, wy, seed);
            let gy = cy as f32 + hash(wx, wy, seed + 17);
            d = d.min((gx - x).hypot(gy - y));
        }
    }
    d
}

pub(crate) fn creer_textures(images: &mut Assets<Image>) -> TexturesCockpit {
    // Peau d'orange : bruit fin et doux (≈ 1 mm), très peu de relief.
    let n_peinture = carte_normales(4.0, |u, v| fbm(u, v, 128, 2, 11));
    // Cuir : pastilles bombées (~3 mm) séparées par des sillons, + ride large.
    let n_cuir = carte_normales(2.6, |u, v| {
        let c = cellules(u, v, 100, 21);
        (1.0 - (1.0 - c).powi(3)).min(1.0) * 0.8 + fbm(u, v, 8, 3, 23) * 0.4
    });
    // Plastique : grain très fin, discret.
    let n_plastique = carte_normales(0.6, |u, v| fbm(u, v, 256, 1, 31));
    // Brossé : stries le long de U (bruit très étiré).
    let n_brosse = carte_normales(1.0, |u, v| fbm(u * 0.02, v, 256, 2, 41));
    // Moquette : bouclettes serrées, relief marqué.
    let n_moquette = carte_normales(5.0, |u, v| fbm(u, v, 256, 2, 51) * 0.7 + cellules(u, v, 160, 53) * 0.3);
    // Tissu : trame croisée.
    let n_tissu = carte_normales(3.0, |u, v| {
        let (a, b) = ((u * 64.0 * std::f32::consts::TAU).sin(), (v * 64.0 * std::f32::consts::TAU).sin());
        (a * b) * 0.3 + fbm(u, v, 64, 2, 61) * 0.5
    });
    let taches = carte(true, |u, v| [0.95 + 0.05 * fbm(u, v, 6, 4, 71); 3]);
    let mr_doux = carte(false, |u, v| [0.0, 0.85 + 0.15 * fbm(u, v, 8, 4, 81), 1.0]);
    let mr_rayures = carte(false, |u, v| {
        // Rayures fines : lignes de bruit très étirées, dans deux directions.
        let r1 = fbm(u * 0.03, v, 256, 1, 91);
        let r2 = fbm(u, v * 0.03, 256, 1, 93);
        let rayure = ((r1 - 0.72).max(0.0) + (r2 - 0.75).max(0.0)) * 4.0;
        let usure = fbm(u, v, 4, 4, 95);
        [0.0, (0.75 + 0.2 * usure + rayure).min(1.0), 1.0]
    });
    let mut add = |i: Image| images.add(i);
    TexturesCockpit {
        n_peinture: add(n_peinture),
        n_cuir: add(n_cuir),
        n_plastique: add(n_plastique),
        n_brosse: add(n_brosse),
        n_moquette: add(n_moquette),
        n_tissu: add(n_tissu),
        taches: add(taches),
        mr_doux: add(mr_doux),
        mr_rayures: add(mr_rayures),
    }
}

/// Ajoute les textures d'un type de surface à un matériau.
fn habiller(m: &mut StandardMaterial, tex: &TexturesCockpit, nom: &str) -> bool {
    let (normale, couleur, mr) = match nom {
        "tableau" | "plaque" => (&tex.n_peinture, Some(&tex.taches), &tex.mr_doux),
        "noir_mat" => (&tex.n_cuir, None, &tex.mr_doux),
        "noir" | "radio" | "bande" | "blanc" | "rouge" | "cadran" => (&tex.n_plastique, None, &tex.mr_doux),
        "chrome" | "gris_clair" | "vis" => (&tex.n_brosse, None, &tex.mr_rayures),
        "cuir_siege" | "couture" => (&tex.n_cuir, Some(&tex.taches), &tex.mr_doux),
        "garnissage" | "garnissage_clair" | "caoutchouc" => (&tex.n_plastique, Some(&tex.taches), &tex.mr_doux),
        "moquette" => (&tex.n_moquette, None, &tex.mr_doux),
        "plafond" | "sangle" => (&tex.n_tissu, None, &tex.mr_doux),
        _ => return false,
    };
    m.normal_map_texture = Some(normale.clone());
    if let Some(c) = couleur {
        m.base_color_texture = Some(c.clone());
    }
    m.metallic_roughness_texture = Some(mr.clone());
    // Les cartes de rugosité valent ~0,85 en moyenne : on relève un peu le
    // facteur pour garder l'aspect réglé dans Blender.
    m.perceptual_roughness = (m.perceptual_roughness * 1.12).min(1.0);
    true
}


/// Habille les matériaux du modèle de cockpit dès qu'ils apparaissent
/// (chaque matériau partagé une seule fois).
pub(crate) fn habiller_cockpit(
    tex: Option<Res<TexturesCockpit>>,
    nouveaux: Query<(Entity, &GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    parents: Query<&Parent>,
    racines: Query<(), Or<(With<CockpitRoot>, With<Yoke>)>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut faits: Local<HashSet<AssetId<StandardMaterial>>>,
) {
    let Some(tex) = tex else { return };
    for (e, nom, m) in &nouveaux {
        if faits.contains(&m.0.id()) {
            continue;
        }
        // Seulement le cockpit (pas les avions extérieurs, aux noms libres).
        if !parents.iter_ancestors(e).any(|a| racines.contains(a)) {
            continue;
        }
        if let Some(mat) = materials.get_mut(&m.0) {
            if habiller(mat, &tex, &nom.0) {
                faits.insert(m.0.id());
            }
        }
    }
}
