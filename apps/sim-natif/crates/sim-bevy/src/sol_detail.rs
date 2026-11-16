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

/// Matériau du sol : standard + détail.
pub(crate) type MatSol = ExtendedMaterial<StandardMaterial, SolDetail>;

const SHADER: Handle<Shader> = Handle::weak_from_u128(0x5a1d_e7a1_0c0b_4b1e_9f3a_2d6e_8c41_7b05);

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct SolDetail {
    #[texture(100)]
    #[sampler(101)]
    pub(crate) detail: Handle<Image>,
}

impl MaterialExtension for SolDetail {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// Texture de détail partagée.
#[derive(Resource)]
pub(crate) struct Detail(pub(crate) Handle<Image>);

impl Detail {
    /// Habille un matériau standard de sol avec le détail.
    pub(crate) fn sol(&self, base: StandardMaterial) -> MatSol {
        ExtendedMaterial { base, extension: SolDetail { detail: self.0.clone() } }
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

/// Grain moyen 0,5 (= ×1 dans le shader). R : fin (touffes, cailloux),
/// G : moyen (plaques d'herbe plus ou moins sèches).
fn image_detail() -> Image {
    const T: u32 = 512;
    let mut data = Vec::with_capacity((T * T * 4) as usize);
    for y in 0..T {
        for x in 0..T {
            let (u, v) = (x as f32 / T as f32, y as f32 / T as f32);
            // Fin : touffes (bruit 64) + grains (bruit 256), contraste marqué.
            let f = fbm(u, v, 64, 3, 301) * 0.6 + fbm(u, v, 256, 1, 303) * 0.4;
            let fin = 0.5 + (f - 0.5) * 1.6;
            // Moyen : plaques douces.
            let m = 0.5 + (fbm(u, v, 8, 4, 305) - 0.5) * 1.2;
            let b = |c: f32| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            data.extend_from_slice(&[b(fin), b(m), 128, 255]);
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
