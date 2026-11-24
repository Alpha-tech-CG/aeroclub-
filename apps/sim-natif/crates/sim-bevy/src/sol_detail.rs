//! Texture de détail du sol : vu depuis un avion posé ou en finale, l'image
//! du sol (30 cm/px au mieux, 10 m/px pour Sentinel-2) est floue. On la module
//! par un grain répété (herbe, terre, gravier) lu en coordonnées monde, qui
//! s'efface avec la distance. Shader : `sol_detail.wgsl` (intégré au binaire).

use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderRef, TextureDimension, TextureFormat};

use crate::decor::{fbm, mip_chain};
use crate::materiaux::cellules;

/// Matériau du sol : standard + détail.
pub(crate) type MatSol = ExtendedMaterial<StandardMaterial, SolDetail>;

const SHADER: Handle<Shader> = Handle::weak_from_u128(0x5a1d_e7a1_0c0b_4b1e_9f3a_2d6e_8c41_7b05);

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct SolDetail {
    #[texture(100)]
    #[sampler(101)]
    pub(crate) detail: Handle<Image>,
    /// x : 1 sur les tuiles fines de la ville (les toits de tôle de la photo,
    /// sous les maisons modélisées, deviennent de la terre battue).
    /// y : 1 sur la campagne (canopée, savane, eau) ; zw : décalage du motif.
    #[uniform(102)]
    pub(crate) params: Vec4,
}

impl MaterialExtension for SolDetail {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// Décalage du motif de canopée : un même point du Congo garde le même motif
/// quel que soit le repère courant.
static ORIGINE_MOTIF: std::sync::Mutex<Vec2> = std::sync::Mutex::new(Vec2::ZERO);

/// Décalage actuel du motif (x, z).
pub(crate) fn motif() -> Vec2 {
    *ORIGINE_MOTIF.lock().unwrap_or_else(|e| e.into_inner())
}

/// Le repère vient de se décaler de `d` : le motif reste attaché au sol.
pub(crate) fn decaler_motif(d: Vec3) {
    *ORIGINE_MOTIF.lock().unwrap_or_else(|e| e.into_inner()) -= Vec2::new(d.x, d.z);
}

/// Texture de détail partagée.
#[derive(Resource)]
pub(crate) struct Detail(pub(crate) Handle<Image>);

impl Detail {
    /// Habille un matériau standard de sol avec le détail.
    pub(crate) fn sol(&self, base: StandardMaterial) -> MatSol {
        ExtendedMaterial { base, extension: SolDetail { detail: self.0.clone(), params: Vec4::ZERO } }
    }

    /// Campagne vue du ciel : canopée, savane, cours d'eau (alpha de l'image).
    pub(crate) fn sol_nature(&self, base: StandardMaterial) -> MatSol {
        ExtendedMaterial { base, extension: SolDetail { detail: self.0.clone(), params: { let m = motif(); Vec4::new(0.0, 1.0, m.x, m.y) } } }
    }

    /// Idem, pour un sol de ville vu de près (tuiles fines).
    pub(crate) fn sol_ville(&self, base: StandardMaterial) -> MatSol {
        ExtendedMaterial { base, extension: SolDetail { detail: self.0.clone(), params: Vec4::new(1.0, 0.0, 0.0, 0.0) } }
    }
}

pub(crate) struct SolDetailPlugin;

impl Plugin for SolDetailPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<Assets<Shader>>()
            .insert(&SHADER, Shader::from_wgsl(include_str!("sol_detail.wgsl"), "sol_detail.wgsl"));
        app.add_plugins(MaterialPlugin::<MatSol>::default());
        let img = image_detail();
        let h = app.world_mut().resource_mut::<Assets<Image>>().add(img);
        app.insert_resource(Detail(h));
    }
}

/// Motifs, moyenne 0,5 (= ×1 dans le shader), un par canal :
/// R herbe (touffes et brins), G plaques moyennes (herbe sèche / verte),
/// B terre et gravier (cailloux), A asphalte / béton (granulats fins).
fn image_detail() -> Image {
    const T: u32 = 512;
    let mut data = Vec::with_capacity((T * T * 4) as usize);
    let b = |c: f32| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    for y in 0..T {
        for x in 0..T {
            let (u, v) = (x as f32 / T as f32, y as f32 / T as f32);
            // Herbe : brins (bruit très fin étiré dans deux directions) sur touffes.
            let brins = fbm(u * 0.25, v, 256, 1, 311).max(fbm(u, v * 0.25, 256, 1, 313));
            let touffes = fbm(u, v, 32, 3, 315);
            let herbe = 0.5 + (brins - 0.55) * 1.4 + (touffes - 0.5) * 0.9;
            // Plaques moyennes.
            let plaques = 0.5 + (fbm(u, v, 8, 4, 305) - 0.5) * 1.2;
            // Terre : cailloux bombés (cellules) sur un fond de mottes.
            let c = cellules(u, v, 96, 321);
            let terre = 0.5 + (0.45 - c) * 0.7 + (fbm(u, v, 24, 3, 323) - 0.5) * 0.8;
            // Asphalte : granulats fins, quelques grains clairs.
            let grain = fbm(u, v, 256, 1, 331);
            let clair = if crate::decor::hash(x as i32, y as i32, 333) > 0.985 { 0.35 } else { 0.0 };
            let asphalte = 0.5 + (grain - 0.5) * 0.8 + clair;
            data.extend_from_slice(&[b(herbe), b(plaques), b(terre), b(asphalte)]);
        }
    }
    let (all, levels) = mip_chain(&data, T, T);
    let mut img = Image::new(
        Extent3d { width: T, height: T, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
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
