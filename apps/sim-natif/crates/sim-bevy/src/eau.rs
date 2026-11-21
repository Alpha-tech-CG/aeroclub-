//! Eau du fleuve Congo et du Pool Malebo : vagues animées qui suivent le vent
//! de la météo (`eau.wgsl`), reflets du ciel et du soleil brisés par le clapot.

use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};

pub(crate) type MatEau = ExtendedMaterial<StandardMaterial, Vagues>;

const SHADER: Handle<Shader> = Handle::weak_from_u128(0x91d4_3e7b_26fa_4c08_bd51_7a3e_c0f2_6e19);

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Vagues {
    /// xy : direction où va l'eau (repère Bevy x, z), z : force (0..1).
    #[uniform(100)]
    pub(crate) vent: Vec4,
}

impl MaterialExtension for Vagues {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// Eau brune du Congo (limon), lisse : les vagues viennent du shader.
pub(crate) fn materiau_eau() -> MatEau {
    ExtendedMaterial {
        base: StandardMaterial { base_color: Color::srgb(0.26, 0.27, 0.20), perceptual_roughness: 0.06, reflectance: 0.6, ..default() },
        extension: Vagues { vent: Vec4::new(0.0, 1.0, 0.3, 0.0) },
    }
}

/// Direction (repère Bevy x, z) vers où souffle un vent venant de `depuis_deg`.
pub(crate) fn direction_sous_le_vent(depuis_deg: f32) -> Vec2 {
    let b = depuis_deg.to_radians();
    // Vers : −(sin b, cos b) en (est, nord) ; Bevy : x = est, z = −nord.
    Vec2::new(-b.sin(), b.cos())
}

pub(crate) struct EauPlugin;

impl Plugin for EauPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<Assets<Shader>>()
            .insert(&SHADER, Shader::from_wgsl(include_str!("eau.wgsl"), "eau.wgsl"));
        app.add_plugins(MaterialPlugin::<MatEau>::default()).add_systems(Update, suivre_vent);
    }
}

/// Le clapot suit le vent de la météo (direction et force).
fn suivre_vent(meteo: Res<crate::meteo::Meteo>, mut mats: ResMut<Assets<MatEau>>, mut dernier: Local<Option<crate::meteo::Ciel>>) {
    if *dernier == Some(meteo.ciel) {
        return;
    }
    *dernier = Some(meteo.ciel);
    let (depuis, kt) = meteo.ciel.reglages().vent;
    let d = direction_sous_le_vent(depuis);
    let force = (kt / 20.0).clamp(0.0, 1.0);
    for (_, m) in mats.iter_mut() {
        m.extension.vent = Vec4::new(d.x, d.y, force, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vent_du_sud_ouest_pousse_l_eau_vers_le_nord_est() {
        // Vent du 225° → l'eau va vers le nord-est : est (+x) et nord (−z).
        let d = direction_sous_le_vent(225.0);
        assert!(d.x > 0.6 && d.y < -0.6, "{d}");
    }
}
