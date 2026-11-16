//! Éclairage d'ambiance par le ciel (image-based lighting) : une carte
//! d'environnement cubique générée à partir des couleurs courantes du ciel
//! (zénith, horizon) et du sol. Elle remplace l'ancienne lumière ambiante
//! uniforme : les faces tournées vers le ciel prennent un bleu doux, celles
//! tournées vers le sol un reflet de savane, et les surfaces lisses (fleuve,
//! vitres, chrome) reflètent le ciel.
//!
//! Deux cubes : `diffus` (très flou, une seule taille) et `speculaire` (chaîne
//! de mips de plus en plus floue : Bevy y lit la rugosité). Ils sont recalculés
//! quand le ciel change (lever, coucher), sans fichier externe.

use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{
    Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
    TextureViewDimension,
};

use crate::render::SkyColors;

/// Taille du plus grand niveau du cube spéculaire (px).
const TAILLE_SPEC: u32 = 64;
const MIPS_SPEC: u32 = 7; // 64 → 1
const TAILLE_DIFF: u32 = 16;

/// Intensité de la carte (équivalent de l'ancienne `AmbientLight`, calée sur captures).
pub(crate) const INTENSITE: f32 = 1100.0;

#[derive(Resource)]
pub(crate) struct CielEnv {
    pub(crate) diffus: Handle<Image>,
    pub(crate) speculaire: Handle<Image>,
    /// Couleur moyenne du sol (savane ou image satellite).
    pub(crate) sol: Color,
}

/// Conversion f32 → f16 (valeurs positives modérées : pas de NaN ni d'infini).
fn f16(v: f32) -> u16 {
    let b = v.max(0.0).to_bits();
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    if exp <= 0 {
        return 0;
    }
    if exp >= 31 {
        return 0x7bff;
    }
    let mant = (b >> 13) & 0x3ff;
    ((exp as u32) << 10 | mant) as u16
}

/// Direction (repère monde) du texel (u, v ∈ [-1, 1]) de la face `f` (ordre +X −X +Y −Y +Z −Z).
fn direction(f: usize, u: f32, v: f32) -> Vec3 {
    match f {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
    .normalize()
}

/// Luminance du ciel vue dans la direction `d`, floutée sur une largeur `flou`
/// (en sinus d'élévation) autour de l'horizon.
fn radiance(d: Vec3, ciel: &SkyColors, sol: Vec3, flou: f32) -> Vec3 {
    // Couleurs désaturées : la lumière diffuse du ciel est moins bleue que le
    // ciel vu en face (sinon tout ce qui est sombre vire au bleu).
    let desat = |c: Color| {
        let v = Vec3::from_slice(&c.to_linear().to_f32_array()[..3]);
        let l = v.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        Vec3::splat(l).lerp(v, 0.55)
    };
    let (z, h) = (desat(ciel.zenith), desat(ciel.horizon));
    // Haut : dégradé horizon → zénith (moyenné quand le flou est grand).
    let y = d.y.max(0.0);
    let t_haut = (y + flou * 0.5).min(1.0).powf(0.55);
    let haut = h.lerp(z, t_haut);
    // Bas : sol vu à travers la brume (plus clair vers l'horizon).
    let bas = sol.lerp(h, (1.0 + d.y).clamp(0.0, 1.0).powf(6.0) * 0.6);
    let t = ((d.y + flou) / (2.0 * flou)).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    bas.lerp(haut, t)
}

fn remplir(taille: u32, mips: u32, flou0: f32, ciel: &SkyColors, sol: Vec3) -> Vec<u8> {
    let mut data = Vec::new();
    for f in 0..6 {
        for m in 0..mips {
            let n = (taille >> m).max(1);
            let flou = (flou0 * 2f32.powi(m as i32)).min(1.0);
            for j in 0..n {
                for i in 0..n {
                    let u = (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                    let v = (j as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                    let c = radiance(direction(f, u, v), ciel, sol, flou);
                    for x in [c.x, c.y, c.z, 1.0] {
                        data.extend_from_slice(&f16(x).to_le_bytes());
                    }
                }
            }
        }
    }
    data
}

fn image_cube(taille: u32, mips: u32, data: Vec<u8>) -> Image {
    Image {
        data,
        texture_descriptor: TextureDescriptor {
            label: Some("ciel_env"),
            size: Extent3d { width: taille, height: taille, depth_or_array_layers: 6 },
            mip_level_count: mips,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        },
        sampler: ImageSampler::Descriptor(ImageSamplerDescriptor::linear()),
        texture_view_descriptor: Some(TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            ..default()
        }),
        asset_usage: RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    }
}

fn donnees(ciel: &SkyColors, sol: Color) -> (Vec<u8>, Vec<u8>) {
    let s = Vec3::from_slice(&sol.to_linear().to_f32_array()[..3]);
    (remplir(TAILLE_DIFF, 1, 0.8, ciel, s), remplir(TAILLE_SPEC, MIPS_SPEC, 0.015, ciel, s))
}

/// Crée les deux cubes (au démarrage).
pub(crate) fn creer(images: &mut Assets<Image>, ciel: &SkyColors, sol: Color) -> CielEnv {
    let (d, s) = donnees(ciel, sol);
    CielEnv {
        diffus: images.add(image_cube(TAILLE_DIFF, 1, d)),
        speculaire: images.add(image_cube(TAILLE_SPEC, MIPS_SPEC, s)),
        sol,
    }
}

/// Recalcule les cubes pour de nouvelles couleurs de ciel.
pub(crate) fn mettre_a_jour(images: &mut Assets<Image>, env: &CielEnv, ciel: &SkyColors) {
    let (d, s) = donnees(ciel, env.sol);
    if let Some(img) = images.get_mut(&env.diffus) {
        img.data = d;
    }
    if let Some(img) = images.get_mut(&env.speculaire) {
        img.data = s;
    }
}

/// Part du ciel encore visible depuis l'intérieur du cockpit (pare-brise et
/// vitres latérales seulement) : on y atténue la carte et on compense par une
/// ambiance neutre, sinon l'habitacle serait éclairé comme en plein air.
const PART_CIEL_COCKPIT: f32 = 0.3;

/// Intensité de la carte du ciel et de l'ambiance résiduelle selon l'heure et la vue.
pub(crate) fn ambiance(
    clock: Res<crate::world::GameClock>,
    mut ambient: ResMut<AmbientLight>,
    cockpit: Query<&Visibility, With<crate::cockpit::CockpitRoot>>,
    mut cams: Query<&mut EnvironmentMapLight, With<crate::camera::ChaseCam>>,
) {
    let h = clock.hours;
    let day = ((h - 6.0) / 12.0).clamp(0.0, 1.0);
    let elev = if (6.0..=18.0).contains(&h) { (day * std::f32::consts::PI).sin() } else { 0.0 };
    let interieur = cockpit.iter().any(|v| *v != Visibility::Hidden);
    let (part, compense) = if interieur { (PART_CIEL_COCKPIT, 380.0) } else { (1.0, 0.0) };
    ambient.brightness = 40.0 + (40.0 + compense) * elev;
    for mut env in &mut cams {
        env.intensity = INTENSITE * part;
    }
}
